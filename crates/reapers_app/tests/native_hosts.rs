//! The installed host must start even when the game is played offline.
#![cfg(not(target_arch = "wasm32"))]

#[test]
fn both_phone_hosts_connect_xr_to_the_scene_renderer() {
	for (platform, manifest) in [
		("android", include_str!("../android/Cargo.toml")),
		("ios", include_str!("../ios/Cargo.toml")),
	] {
		let manifest: toml::Value = toml::from_str(manifest).unwrap();
		let target = format!("cfg(target_os = \"{platform}\")");
		let features = manifest["target"][&target]["dependencies"]["leptoskit_xr"]["features"]
			.as_array()
			.unwrap();
		assert!(
			features
				.iter()
				.any(|feature| feature.as_str() == Some("scene3d")),
			"{platform} must install the live camera feed, not only the tracking plugin"
		);
	}
}

#[test]
fn the_native_websocket_factory_starts_with_the_shipped_options() {
	let config: toml::Value = toml::from_str(include_str!("../leptoskit.toml")).unwrap();
	let options = &config["native"]["plugin-options"]["websocket"];
	let json = serde_json::to_string(options).unwrap();
	leptoskit_plugin_websocket::from_config(&json)
		.expect("the native host's WebSocket plugin must start before the first screen");
}

/// Android 13 and later deliver Back only to an `OnBackInvokedCallback`, and
/// Android 16 requires the manifest to opt in. The activity is hand-written
/// (the CLI only scaffolds it), so hold it to the pinned bridge's contract:
/// register the callback, offer Back to the guest asynchronously, and leave
/// only when the guest declines.
#[test]
fn the_android_activity_offers_system_back_to_the_guest() {
	let activity = include_str!("../android/app/src/main/java/MainActivity.kt");
	assert!(activity.contains(
		"onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT)"
	));
	assert!(activity.contains("view.offerSystemBack { wentBack -> if (!wentBack) leave() }"));
	assert!(activity.contains("override fun onBackPressed() = offerSystemBack()"));
	assert!(
		!activity.contains("getMethod(\"offerSystemBack\")"),
		"the zero-argument reflective lookup the bridge never had must not come back"
	);

	let manifest = include_str!("../android/app/src/main/AndroidManifest.xml");
	assert!(
		manifest.contains(r#"android:enableOnBackInvokedCallback="true""#),
		"Android 13 and later only deliver Back when the app opts in"
	);

	let guest = include_str!("../src/guest.rs");
	assert!(
		guest.contains("pub extern \"C\" fn leptoskit_system_back() -> i32"),
		"the export the host offers Back to must stay"
	);
}
