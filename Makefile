.PHONY: gate0 gate1 gate2 gate3 gate4 gate5 gate6 ffi apple android web test

ffi:
	cargo build -p wys-ffi --release

gate0:
	cargo test -p wys-test -- harness
	cargo test -p wys-ffi --offline

gate1:
	cargo test -p wys-core --offline
	cargo test -p wys-test -- gate1 --offline

gate2:
	cargo test -p wys-codec --offline
	cargo test -p wys-test -- gate2 --offline

apple: ffi
	cd apple && swift test

gate3: gate2 apple
	./scripts/test-apple.sh

gate4: gate3
	cargo test -p wys-core --offline --test gate4
	cd apple && swift test --filter Plugin

gate5: gate4
	./scripts/test-android.sh

gate6: gate5
	./scripts/test-web.sh

test: gate0 gate1 gate2
