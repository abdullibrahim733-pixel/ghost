# Ghost Compiler Environment Setup
# Source this file: source setup_env.sh

export GHOST_HOME="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

# --- Auto-detect snap LLVM ---
# Prefer LLVM 18 over 19 (tested/stable)
SNAP_LLVM=""
for ver in 18 19; do
    for snapdir in /snap/kf6-core24/*/usr/lib/llvm-$ver/bin; do
        if [ -f "$snapdir/llc" ]; then
            SNAP_LLVM="$(dirname "$snapdir")"
            break 2
        fi
    done
done

if [ -z "$SNAP_LLVM" ]; then
    echo "ERROR: LLVM toolchain not found in snap kf6-core24"
    echo "Install with: snap install kf6-core24"
    return 1
fi

export LLVM_DIR="$SNAP_LLVM"
export PATH="$LLVM_DIR/bin:$PATH"
export LD_LIBRARY_PATH="$LLVM_DIR/lib:$LLVM_DIR/lib/x86_64-linux-gnu:$SNAP_LLVM/../../usr/lib/x86_64-linux-gnu:$LD_LIBRARY_PATH"

# --- Rustup rust-lld (for RISC-V linking if available) ---
RUST_LLD="$HOME/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/gcc-ld/ld.lld"
if [ ! -f "$RUST_LLD" ]; then
    RUST_LLD="$HOME/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/lib/rustlib/x86_64-unknown-linux-gnu/bin/rust-lld"
fi
if [ -f "$RUST_LLD" ]; then
    export PATH="$(dirname "$RUST_LLD"):$PATH"
    # Symlink rust-lld as ld.lld if missing
    if [ ! -f "$(dirname "$RUST_LLD")/ld.lld" ]; then
        ln -sf "$RUST_LLD" "$(dirname "$RUST_LLD")/ld.lld" 2>/dev/null || true
    fi
fi

# --- ARM bare-metal tools ---
ARM_GCC="$(command -v arm-none-eabi-gcc 2>/dev/null || true)"

echo "Ghost environment ready"
echo "  LLVM:  $(llc --version 2>&1 | head -1)"
echo "  Clang: $(clang --version 2>&1 | head -1)"
echo "  ARC:   $(arm-none-eabi-gcc --version 2>&1 | head -1)"
echo "  LLD:   $(ld.lld --version 2>&1 2>/dev/null || echo 'not available')"
echo "  Objcopy: $(arm-none-eabi-objcopy --version 2>&1 | head -1)"