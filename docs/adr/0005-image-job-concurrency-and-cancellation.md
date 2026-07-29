# Bound concurrency within one cancellable image job

Each window runs at most one cancellable image job. Image2 1K batch items may run with up to five requests in parallel, while Image2 2K/4K/pro work is serialized across application processes with a file lock; Grok multi-result generation passes its requested count to the service, and Grok batch editing is unsupported. Retries, routing changes, and fallbacks remain part of the same job and are surfaced as progress and result notes, preventing accidental duplicate jobs while allowing queued or in-flight work to be stopped from the UI.
