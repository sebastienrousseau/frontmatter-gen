# POSIX-compatible Makefile for frontmatter-gen
# Works on macOS, Linux, and WSL without modification.
#
# Usage:
#   make           — run check + clippy + test (default)
#   make test      — run all tests (all features)
#   make clippy    — run clippy lints, warnings denied
#   make fmt       — check formatting
#   make lint      — docs lint: markdownlint + codespell + REUSE
#   make deny      — cargo-deny supply-chain checks
#   make vet       — cargo-vet provenance check (--locked)
#   make audit     — cargo-audit advisory check
#   make doc       — build documentation with warnings denied
#   make coverage  — line/function coverage via cargo-llvm-cov (nightly)
#   make miri      — run the lib test suite under Miri (nightly)
#   make fuzz      — build every fuzz target and replay the corpus (nightly)
#   make examples  — run every example to completion
#   make bench-smoke — compile and run each bench once, no measurement
#   make versions  — every version-bearing file agrees with Cargo.toml
#   make man       — write the manual pages of fmg to target/man
#   make install   — install fmg and its manual pages under PREFIX
#   make uninstall — remove what install put there
#   make man-check — install into an empty folder and check the pages
#   make sbom      — generate a software bill of materials
#   make demo      — regenerate .github/demo.gif via VHS
#   make clean     — remove build artifacts

.PHONY: all check clippy test fmt lint deny vet audit doc coverage miri fuzz examples bench-smoke versions sbom demo clean \
        man install uninstall man-check

PREFIX  ?= /usr/local
BINDIR  ?= $(PREFIX)/bin
MANDIR  ?= $(PREFIX)/share/man/man1
INSTALL ?= install

all: check clippy test

check:
	cargo check --all-features --all-targets

clippy:
	cargo clippy --all-features --all-targets -- -D warnings

test:
	cargo test --all-features

fmt:
	cargo fmt --all -- --check

# Docs lint: structure only for Markdown, British spellings allowed,
# REUSE 3.3 compliance. `reuse` runs through uvx so the gate does not
# depend on a system Python install.
lint:
	npx --yes markdownlint-cli2 "**/*.md" "!target/**" "!fuzz/**" "!node_modules/**"
	uvx codespell
	uvx --with chardet reuse lint

deny:
	cargo deny check

vet:
	cargo vet --locked

audit:
	cargo audit --deny warnings

doc:
	RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features

# Coverage as CI measures it. The gate is 100% lines across the
# entire crate (library and CLI entry point).
coverage:
	cargo +nightly llvm-cov --all-features --locked \
	  --fail-under-lines 100

miri:
	MIRIFLAGS="-Zmiri-strict-provenance -Zmiri-tree-borrows" \
	  cargo +nightly miri test --lib --locked

# Build every target, then replay the seed corpus and the regression
# inputs (where a target has any) without generating new ones. Mirrors
# the per-push CI gate.
fuzz:
	cd fuzz && cargo +nightly fuzz build
	cd fuzz && for t in $$(cargo +nightly fuzz list); do \
	  r=""; [ -d "regressions/$$t" ] && r="regressions/$$t"; \
	  cargo +nightly fuzz run "$$t" -- -runs=0 "corpus/$$t" $$r || exit 1; \
	done

# Every declared [[example]] target. The names in Cargo.toml differ from
# the file stems (`error` vs `error_examples.rs`), so the list comes
# from cargo metadata rather than from the directory listing.
examples:
	@cargo metadata --no-deps --format-version 1 \
	  | python3 -c 'import json,sys; print("\n".join(t["name"] for p in json.load(sys.stdin)["packages"] for t in p["targets"] if "example" in t["kind"]))' \
	  | while read -r name; do \
	      echo "== $$name"; \
	      cargo run --quiet --all-features --example "$$name" >/dev/null || exit 1; \
	    done

bench-smoke:
	cargo bench --all-features -- --test

versions:
	./scripts/verify-release-versions.sh

# The pages come from the definition of the command line
# (examples/gen_man.rs); nothing generated is committed.
man:
	rm -rf target/man
	cargo run --quiet --locked --features cli --example gen_man -- target/man

install: man
	cargo build --release --locked --features cli --bin fmg
	$(INSTALL) -d "$(DESTDIR)$(BINDIR)" "$(DESTDIR)$(MANDIR)"
	$(INSTALL) -m 755 target/release/fmg "$(DESTDIR)$(BINDIR)/fmg"
	$(INSTALL) -m 644 target/man/*.1 "$(DESTDIR)$(MANDIR)"

uninstall:
	rm -f "$(DESTDIR)$(BINDIR)/fmg" "$(DESTDIR)$(MANDIR)/fmg.1" \
	  "$(DESTDIR)$(MANDIR)"/fmg-*.1

man-check:
	rm -rf target/stage
	$(MAKE) DESTDIR=target/stage PREFIX=/usr install
	./scripts/check-man.sh target/stage/usr

sbom:
	cargo tree --edges normal --prefix depth --format '{p} {l}' > SBOM.txt
	@echo "SBOM written to SBOM.txt"

demo:
	vhs .github/demo.tape

clean:
	cargo clean
