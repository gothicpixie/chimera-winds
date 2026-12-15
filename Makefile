# The project's fast, offline check (after the first build has fetched the engine).
.PHONY: verify
verify:
	cargo test --workspace
	cargo test -p chimera-winds-plugin --features harmonica --lib --test clap_host --test realtime
	cargo test -p chimera-winds-plugin --features harmonica-v1 --lib --test clap_host --test realtime
