# Accept validated local image inputs only

The desktop UI accepts PNG, JPEG, and WebP through file selection, drag-and-drop, or clipboard paste, but does not accept arbitrary remote input URLs. Rust fully decodes every input before upload, limits each file to 4MB, limits multi-reference input to 2–10 files and 8MB total, limits batch editing to 20 files, and validates optional masks as same-size alpha PNGs; Grok disables mask input because silently ignoring an edit boundary would violate user intent.
