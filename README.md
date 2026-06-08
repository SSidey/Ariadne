# Ariadne

A Rust-based smart router for local llama.cpp models.

## Features
- OpenAI-compatible `/v1/chat/completions` endpoint
- Smart routing across 3 Qwen models by task type
- Request forwarding to local llama.cpp servers
- Tracing/logging of routing decisions

## Setup

### 1. Start the local LLM servers
Run the provided `start-llama-server.bat` from the `E:\AI\` directory to start all 3 models:
- **3B (Port 8081)** - Autocomplete: Fast, lightweight completions
- **14B (Port 8082)** - Coding: Better at tool use and function calls
- **32B (Port 8083)** - Reasoning: Complex analysis and deep reasoning

### 2. Run Ariadne
```bash
cargo run
```

Ariadne will start on `http://0.0.0.0:3000`

## How It Works

The router analyzes incoming requests and automatically routes them to the best model:

- **3B Model (Autocomplete)** ← Default for general chat
- **14B Model (Coding)** ← Requests mentioning: "tool", "function_call", "code"
- **32B Model (Reasoning)** ← Requests mentioning: "reason", "why", "think"

## Usage

Send a POST request to the OpenAI-compatible endpoint:

```bash
curl -X POST http://localhost:3000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "ignored",
    "messages": [
      {"role": "user", "content": "Help me reason through this problem"}
    ],
    "temperature": 0.7
  }'
```

The response includes:
- `model_selected`: Name of the selected model
- `routed_to`: The URL of the target llama.cpp server
- `task_type`: The detected task type
- `response`: The actual response from the model

