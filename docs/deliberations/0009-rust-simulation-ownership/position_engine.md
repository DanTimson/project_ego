# Engine-side assessment

CX-037 measured actual identical weighted grid batches under GD, Rust and
GDExtension, with substantial Rust advantage surviving JSON bridge overhead;
two modern engines loaded the prototype. This is kernel evidence, not
end-to-end acceleration. CX-038 retired the engine-version regression risk
on 4.8. The architecture inventory shows a real core/presentation boundary
but Godot value/identity/callback coupling requires staged conversion.
A pure Rust simulation library with a thin typed adapter and one owner per
migrated subsystem enables headless testing, deterministic command streams,
search/AI workers and parallel speculation without presentation. Do not
wholesale rewrite or retain two live runtime implementations. Preserve
existing GD interfaces while migrating units. Shipping native extensions
adds real build/export/platform costs; actual Windows public/private smokes
and rollback gates are prerequisites. Existing oracle remains independent.
