use serde_json::{json, Value};
use reqwest::Client;

fn detect_task_type(payload: &Value) -> &'static str {
    let messages = payload["messages"].as_array();

    if let Some(msgs) = messages {
        // Prefer user messages for intent detection to avoid system prompts biasing routing
        let joined: String = msgs.iter()
            .filter(|m| m["role"].as_str().unwrap_or("") == "user")
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join(" ");

        let lower = joined.to_lowercase();

        if !lower.is_empty() {
            if lower.contains("tool") || lower.contains("function_call") {
                return "tool";
            }
            if lower.contains("edit") || lower.contains("rewrite") {
                return "edit";
            }
            if lower.contains("reason") || lower.contains("why") || lower.contains("think") {
                return "reasoning";
            }

            return "chat";
        }

        // Fallback: if no user messages, inspect all messages
        let joined_all: String = msgs.iter()
            .filter_map(|m| m["content"].as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let lower_all = joined_all.to_lowercase();
        if lower_all.contains("tool") || lower_all.contains("function_call") {
            return "tool";
        }
        if lower_all.contains("edit") || lower_all.contains("rewrite") {
            return "edit";
        }
        if lower_all.contains("reason") || lower_all.contains("why") || lower_all.contains("think") {
            return "reasoning";
        }
    }

    "chat"
}

fn pick_model(task: &str) -> (&'static str, &'static str) {
    match task {
        "tool" => ("http://localhost:8082", "14B - Qwen Coder"),
        "edit" => ("http://localhost:8081", "3B - Qwen Autocomplete"),
        "reasoning" => ("http://localhost:8083", "32B - Qwen Reasoning"),
        _ => ("http://localhost:8081", "3B - Qwen Autocomplete"),
    }
}

pub async fn route_request(payload: &Value) -> Value {
    let task = detect_task_type(payload);
    let (model_url, model_name) = pick_model(task);

    tracing::info!("Routing {} request to {}", task, model_url);

    let client = Client::new();
    
    match client
        .post(format!("{}/v1/chat/completions", model_url))
        .json(payload)
        .send()
        .await
    {
        Ok(response) => {
            // Read raw text first so we can always log the exact response for debugging
            match response.text().await {
                Ok(text) => {
                    // Try to parse JSON from the raw text
                    match serde_json::from_str::<Value>(&text) {
                        Ok(body) => {
                            json!({
                                "model_selected": model_name,
                                "routed_to": model_url,
                                "task_type": task,
                                "response": body
                            })
                        }
                        Err(e) => {
                            // Log the parse error and the raw response to the terminal for diagnosis
                            tracing::error!("Failed to parse JSON from {}: {}\nRaw response: {}", model_url, e, text);
                            // Also print to stdout/stderr so it's visible in the running terminal
                            eprintln!("[ARIADNE] Failed to parse JSON from {}: {}\nRaw response:\n{}", model_url, e, text);
                            json!({
                                "error": "Failed to parse model response",
                                "details": e.to_string(),
                                "raw_response": text
                            })
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Failed to read response text from {}: {}", model_url, e);
                    eprintln!("[ARIADNE] Failed to read response text from {}: {}", model_url, e);
                    json!({
                        "error": "Failed to read model response",
                        "details": e.to_string()
                    })
                }
            }
        }
        Err(e) => {
            tracing::error!("Failed to reach {} for {} task: {}", model_url, task, e);
            json!({
                "error": "Failed to reach model server",
                "model": model_url,
                "task": task,
                "details": e.to_string()
            })
        }
    }
}
