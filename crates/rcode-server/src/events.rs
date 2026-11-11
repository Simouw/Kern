use std::convert::Infallible;
use std::time::Duration;

use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use futures::Stream;
use rcode_schema::{EventId, EventPayload, SessionId};
use serde::Deserialize;
use serde_json::json;

use crate::api::ApiResult;
use crate::AppState;

#[derive(Deserialize)]
pub struct EventQuery {
    #[serde(rename = "sessionID")]
    pub session_id: Option<String>,
    #[serde(default)]
    pub after: u64,
}

/// SSE stream with durable replay. Clients reconnect with `after=<last seq>`.
pub async fn events(
    State(state): State<AppState>,
    Query(query): Query<EventQuery>,
) -> ApiResult<Sse<impl Stream<Item = Result<Event, Infallible>>>> {
    let session = match query.session_id.as_deref() {
        Some(value) => Some(
            SessionId::parse(value)
                .ok_or_else(|| crate::api::ApiError::bad_request("invalid session id"))?,
        ),
        None => None,
    };
    let replay = match &session {
        Some(session) => state
            .store
            .list_events(session.as_str(), query.after, 1000)
            .unwrap_or_default(),
        None => Vec::new(),
    };
    let mut receiver = state.bus.subscribe();

    let stream = async_stream::stream! {
        yield Ok(sse_event(
            EventId::new(),
            0,
            &EventPayload::ServerConnected {
                version: rcode_schema::RCODE_VERSION.to_string(),
            },
        ));
        for event in replay {
            yield Ok(sse_event(event.id.clone(), event.seq, &event.payload));
        }
        loop {
            match receiver.recv().await {
                Ok(event) => {
                    if let Some(session) = &session {
                        if event.payload.session_id() != Some(session) {
                            continue;
                        }
                    }
                    yield Ok(sse_event(event.id.clone(), event.seq, &event.payload));
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!(skipped, "SSE client lagged; client should replay from its cursor");
                    continue;
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
            }
        }
    };

    Ok(Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    ))
}

fn sse_event(id: EventId, seq: u64, payload: &EventPayload) -> Event {
    let mut wire = payload.to_wire();
    if let Some(object) = wire.as_object_mut() {
        object.insert("seq".into(), json!(seq));
        object.insert("id".into(), json!(id.as_str()));
    }
    Event::default().id(id.as_str()).data(wire.to_string())
}
