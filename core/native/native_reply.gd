class_name NativeReply
extends RefCounted

## Legacy typed search/draw signatures cannot carry a refusal. Abort on a broken
## internal invariant rather than let GDScript return a default array or zero.
## Recoverable callers use the native tagged reply directly instead.
static func require(reply: Dictionary) -> Variant:
	var ok: Variant = reply.get("ok")
	if not (ok is bool and ok) or not reply.has("value"):
		var message := "ego_core/1 fatal native invariant: %s" % reply.get("error", "malformed reply")
		push_error(message)
		OS.crash(message)
	return reply.value
