use godot::prelude::*;
struct Probe;
// SAFETY: gdext manages registration; no custom lifecycle hooks.
#[gdextension]
unsafe impl ExtensionLibrary for Probe {}

#[derive(GodotClass)]
#[class(init, base=RefCounted)]
struct Cx037Bridge {}
#[godot_api]
impl Cx037Bridge {
    #[func]
    fn run_json(&self, input: GString) -> GString {
        match ego_core::run(&input.to_string()) {
            Ok(s) => GString::from(s.as_str()),
            Err(_) => GString::from(ego_core::ERROR),
        }
    }
}
