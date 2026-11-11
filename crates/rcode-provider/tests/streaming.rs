//! End-to-end streaming tests against local mock servers speaking the real wire
//! formats. No network and no credentials.

use std::convert::Infallible;
use std::time::Duration;

use axum::body::Body;
use axum::response::Response;
use axum::routing::post;
use axum::Router;
use futures::StreamExt;
use rcode_provider::{build_model, ClientConfig};
use rcode_schema::llm::{FinishReason, LlmContent, LlmEvent, LlmMessage, LlmRequest, LlmRole};
use rcode_schema::{ModelInfo, Protocol};
use tokio_util::sync::CancellationToken;

async fn mock_openai() -> Response {
    let chunks = vec![
        r#"data: {"choices":[{"delta":{"content":"Hel"}}]}"#,
        r#"data: {"choices":[{"delta":{"content":"lo"}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"read","arguments":"{\"pa"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"th\":\"a\"}"}}]}}]}"#,
        r#"data: {"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":{"prompt_tokens":3,"completion_tokens":4,"prompt_tokens_details":{"cached_tokens":1}}}"#,
        "data: [DONE]",
    ];
    let stream = futures::stream::iter(
        chunks
            .into_iter()
            .map(|chunk| Ok::<_, Infallible>(format!("{chunk}\n\n"))),
    );
    Response::builder()
        .status(200)
        .header("content-type", "text/event-stream")
        .body(Body::from_stream(stream))
        .expect("response")
}

async fn mock_anthropic() -> Response {
    let chunks = [
        "event: message_start\ndata: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":7,\"cache_read_input_tokens\":2}}}",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"text_delta\",\"text\":\"Hi\"}}",
        "event: content_block_start\ndata: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"edit\"}}",
        "event: content_block_delta\ndata: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"path\\\":\\\"a.txt\\\"}\"}}",
        "event: content_block_stop\ndata: {\"type\":\"content_block_stop\",\"index\":1}",
        "event: message_delta\ndata: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":9}}",
        "event: message_stop\ndata: {\"type\":\"message_stop\"}",
    ];
    let stream = futures::stream::iter(
        chunks
            .into_iter()
            .map(|chunk| Ok::<_, Infallible>(format!("{chunk}\n\n"))),
    );
    Response::builder()
        .status(200)
        .header("content-type", "text/event-stream")
        .body(Body::from_stream(stream))
        .expect("response")
}

async fn spawn(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0u16))
        .await
        .expect("bind");
    let address = listener.local_addr().expect("addr");
    tokio::spawn(async move {
        axum::serve(listener, router).await.expect("serve");
    });
    format!("http://{address}")
}

fn request(provider: &str, model: &str) -> LlmRequest {
    LlmRequest {
        provider_id: provider.into(),
        model_id: model.into(),
        variant: None,
        system: Some("system".into()),
        messages: vec![LlmMessage {
            role: LlmRole::User,
            content: vec![LlmContent::Text { text: "go".into() }],
        }],
        tools: vec![],
        temperature: None,
        max_tokens: Some(64),
        reasoning: false,
        session_id: Some("ses_test".into()),
        project_id: Some("prj_test".into()),
    }
}

async fn collect(mut stream: rcode_provider::LlmStream) -> Vec<LlmEvent> {
    let mut events = Vec::new();
    while let Some(item) = stream.next().await {
        match item {
            Ok(event) => events.push(event),
            Err(error) => panic!("stream error: {error}"),
        }
    }
    events
}

#[tokio::test]
async fn openai_chat_streams_text_tool_call_and_usage() {
    let base = spawn(Router::new().route("/chat/completions", post(mock_openai))).await;
    let model = build_model(
        reqwest::Client::new(),
        "mock",
        ModelInfo {
            id: "mock".into(),
            reasoning: true,
            ..Default::default()
        },
        base,
        Protocol::ChatCompletions,
        ClientConfig::with_key("test"),
    )
    .expect("model");
    let events = collect(
        model
            .stream(request("mock", "mock"), CancellationToken::new())
            .await
            .expect("stream"),
    )
    .await;

    let text: String = events
        .iter()
        .filter_map(|event| match event {
            LlmEvent::TextDelta { text } => Some(text.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Hello");
    let call = events
        .iter()
        .find_map(|event| match event {
            LlmEvent::ToolCall {
                name, arguments, ..
            } => Some((name.clone(), arguments.clone())),
            _ => None,
        })
        .expect("tool call");
    assert_eq!(call.0, "read");
    assert_eq!(call.1["path"], "a");
    let usage = events
        .iter()
        .find_map(|event| match event {
            LlmEvent::Usage { tokens } => Some(*tokens),
            _ => None,
        })
        .expect("usage");
    assert_eq!(usage.input, 3);
    assert_eq!(usage.output, 4);
    assert_eq!(usage.cache_read, 1);
    assert_eq!(
        events.last(),
        Some(&LlmEvent::Finish {
            reason: FinishReason::ToolCalls
        })
    );
}

#[tokio::test]
async fn anthropic_streams_text_tool_use_and_usage() {
    let base = spawn(Router::new().route("/messages", post(mock_anthropic))).await;
    let model = build_model(
        reqwest::Client::new(),
        "mock",
        ModelInfo {
            id: "mock".into(),
            ..Default::default()
        },
        base,
        Protocol::Messages,
        ClientConfig::with_key("test"),
    )
    .expect("model");
    let events = collect(
        model
            .stream(request("mock", "mock"), CancellationToken::new())
            .await
            .expect("stream"),
    )
    .await;

    assert!(events
        .iter()
        .any(|event| matches!(event, LlmEvent::TextDelta { text } if text == "Hi")));
    let call = events
        .iter()
        .find_map(|event| match event {
            LlmEvent::ToolCall {
                name, arguments, ..
            } => Some((name.clone(), arguments.clone())),
            _ => None,
        })
        .expect("tool call");
    assert_eq!(call.0, "edit");
    assert_eq!(call.1["path"], "a.txt");
    assert!(events.iter().any(|event| matches!(
        event,
        LlmEvent::Usage { tokens } if tokens.input == 7 && tokens.output == 9 && tokens.cache_read == 2
    )));
    assert_eq!(
        events.last(),
        Some(&LlmEvent::Finish {
            reason: FinishReason::ToolCalls
        })
    );
}

#[tokio::test]
async fn cancellation_stops_the_stream() {
    let base = spawn(Router::new().route(
        "/chat/completions",
        post(|| async {
            let stream = futures::stream::pending::<Result<String, Infallible>>();
            Response::builder()
                .status(200)
                .header("content-type", "text/event-stream")
                .body(Body::from_stream(stream))
                .expect("response")
        }),
    ))
    .await;
    let model = build_model(
        reqwest::Client::new(),
        "mock",
        ModelInfo::default(),
        base,
        Protocol::ChatCompletions,
        ClientConfig::with_key("test"),
    )
    .expect("model");
    let cancel = CancellationToken::new();
    let mut stream = model
        .stream(request("mock", "mock"), cancel.clone())
        .await
        .expect("stream");
    let task = tokio::spawn(async move {
        let mut seen = Vec::new();
        while let Some(item) = stream.next().await {
            seen.push(item);
        }
        seen
    });
    tokio::time::sleep(Duration::from_millis(80)).await;
    cancel.cancel();
    let events = tokio::time::timeout(Duration::from_secs(3), task)
        .await
        .expect("cancel timeout")
        .expect("join");
    assert!(events
        .iter()
        .any(|item| matches!(item, Err(rcode_schema::llm::ProviderError::Cancelled))));
}
