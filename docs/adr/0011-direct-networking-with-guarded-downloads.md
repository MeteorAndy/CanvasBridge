# Use direct networking with guarded result downloads

Image requests connect directly by default, with an advanced opt-in for system or environment proxies. The backend prefers URL responses and retries with `b64_json` when download or validation fails, permits only HTTP/HTTPS public destinations, blocks redirects and private or reserved addresses, allows fake-ip results only for configured trusted CDN hosts, caps each image at 25MB with a total download timeout, and identifies itself with its own User-Agent rather than impersonating another client.
