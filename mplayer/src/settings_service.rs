use mplayer_core::*;
use std::time::Duration;
use tokio::sync::watch;
use tracing::Instrument;

pub(super) async fn restore(store: &Store) -> Result<SettingsSnapshot> {
    let volume = store
        .get_setting("volume")
        .await?
        .and_then(|value| value.parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .unwrap_or(1.0)
        .clamp(0.0, 1.0);
    let device = store
        .get_setting("output_device")
        .await?
        .filter(|value| !value.is_empty());
    Ok(SettingsSnapshot {
        volume,
        device,
        remember_playqueue: store.remembers_playqueue().await?,
        error: None,
    })
}

pub(super) async fn run(
    store: Store,
    mut desired: watch::Receiver<SettingsUpdate>,
    output: watch::Sender<SettingsSnapshot>,
) -> Result<()> {
    let mut state = output.borrow().clone();
    let mut deadline = tokio::time::Instant::now() + Duration::from_millis(500);
    let mut closing = false;
    let mut saved_queue_preference = None;
    let mut saved_queue_update = None;
    loop {
        let update = desired.borrow_and_update().clone();
        let volume_dirty = state.volume != update.volume.payload;
        let device_dirty = state.device != update.device.payload;
        let queue_preference = update
            .remember_playqueue
            .as_ref()
            .filter(|command| saved_queue_preference != Some(command.trace.id));
        let queue_update = update
            .playqueue
            .as_ref()
            .filter(|command| saved_queue_update != Some(command.trace.id));
        let queue_trace = queue_preference
            .map(|command| &command.trace)
            .or_else(|| queue_update.map(|command| &command.trace));
        if queue_trace.is_some()
            || device_dirty
            || (volume_dirty && (closing || tokio::time::Instant::now() >= deadline))
        {
            let result: Result<()> = async {
                if let Some(trace) = queue_trace {
                    let track_ids = update
                        .playqueue
                        .as_ref()
                        .map_or(&[][..], |command| command.payload.as_ref());
                    async {
                        match queue_preference {
                            Some(command) => {
                                store
                                    .set_remember_playqueue(command.payload, track_ids)
                                    .await
                            }
                            None => store.save_playqueue(track_ids).await,
                        }
                    }
                    .instrument(trace.span.clone())
                    .await
                    .inspect_err(|error| trace.failed("settings", error))?;
                    if let Some(command) = queue_preference {
                        state.remember_playqueue = command.payload;
                        saved_queue_preference = Some(command.trace.id);
                    }
                    saved_queue_update = update.playqueue.as_ref().map(|command| command.trace.id);
                    trace.event("settings", "persisted_playqueue");
                }
                if device_dirty {
                    store
                        .set_setting(
                            "output_device",
                            update.device.payload.as_deref().unwrap_or(""),
                        )
                        .instrument(update.device.trace.span.clone())
                        .await
                        .inspect_err(|error| update.device.trace.failed("settings", error))?;
                    state.device = update.device.payload;
                    update.device.trace.event("settings", "persisted_device");
                }
                if volume_dirty && (closing || tokio::time::Instant::now() >= deadline) {
                    store
                        .set_setting("volume", &update.volume.payload.to_string())
                        .instrument(update.volume.trace.span.clone())
                        .await
                        .inspect_err(|error| update.volume.trace.failed("settings", error))?;
                    state.volume = update.volume.payload;
                    update.volume.trace.event("settings", "persisted_volume");
                }
                Ok(())
            }
            .await;
            state.error = result.as_ref().err().map(ToString::to_string);
            if let Err(error) = &result {
                tracing::warn!(%error, "could not save settings");
            }
            publish_changed(&output, &state);
            if closing {
                return result;
            }
            deadline = tokio::time::Instant::now() + Duration::from_millis(500);
        } else if closing {
            return Ok(());
        }
        tokio::select! {
            changed = desired.changed() => { closing = changed.is_err(); }
            _ = tokio::time::sleep_until(deadline), if (queue_trace.is_some() && state.error.is_some()) || state.volume != desired.borrow().volume.payload || state.device != desired.borrow().device.payload => {}
        }
    }
}
