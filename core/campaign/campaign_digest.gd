class_name CampaignDigest
extends RefCounted

## Adapter-supplied digest for native campaign identity/token calculations.
## Uses Godot's built-in SHA-256; no Rust cryptography dependency is added.
func sha256_hex(text: String) -> String:
	return text.sha256_text()
