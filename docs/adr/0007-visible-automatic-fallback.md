# Allow automatic fallback without hiding degraded output

Recoverable Image2 2K/4K failures may automatically fall back to the chat-stream route by default, with an advanced setting to require strict failure instead. Every fallback result records the route change, requested and actual sizes, and whether the requested size was honored, because returning a usable ~1.57MP image is preferable to discarding the job but must never be presented as exact 2K/4K output.
