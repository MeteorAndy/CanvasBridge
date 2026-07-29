# Save image results in the backend before returning them

The Rust backend will validate and save every generated image, then return paths and result metadata for the UI to display. New installations use a `micu-out` directory under the system Pictures directory, with the existing gallery-directory override retained; this avoids repeatedly copying large batch and 4K base64 payloads through Tauri IPC and gives desktop workflows the same automatic-persistence guarantee as `micu-image-mcp`.
