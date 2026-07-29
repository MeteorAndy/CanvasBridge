# Port micu image behavior into the native backend

The desktop application will adopt the documented behavior of `micu-image-mcp` inside its existing Rust backend and React UI, while remaining a desktop API client rather than embedding the Python MCP server or exposing an MCP transport. This keeps configuration, request execution, and gallery storage in one application boundary and avoids requiring users to install and supervise a second runtime; the upstream repository remains the behavioral reference for routing, validation, retries, image handling, and capability constraints.
