# Allow automatic fallback without hiding degraded output

OpenAI-compatible relay requests may fall back to the chat-stream route on recoverable errors when the fallback setting is enabled. Fallback requests keep the selected model. Each result records the route change, requested and actual sizes, and whether the requested size was honored.
