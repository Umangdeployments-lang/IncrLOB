#!/usr/bin/env bash
# IncrLOB Setup Script
# Run this script to install dependencies and build the project

set -e

echo "╔══════════════════════════════════════════════════════════════╗"
echo "║                    IncrLOB Setup v0.1.0                       ║"
echo "╚══════════════════════════════════════════════════════════════╝"
echo ""

# Check for Rust
if ! command -v cargo &> /dev/null; then
    echo "📦 Rust not found. Installing via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
    echo "✅ Rust installed"
else
    echo "✅ Rust found: $(rustc --version)"
fi

# Update Rust
echo "🔄 Updating Rust toolchain..."
rustup update stable

# Install additional components
rustup component add rustfmt clippy

# Build workspace
echo "🔨 Building IncrLOB workspace..."
cargo build --workspace --release

# Install maturin for Python bindings
echo "🐍 Installing maturin for PyO3..."
pip install maturin

# Build Python package
echo "📦 Building Python package..."
cd python/incrlob
maturin develop --release
cd ../..

# Build web dashboard
echo "🌐 Building web dashboard..."
cd web
if command -v pnpm &> /dev/null; then
    pnpm install
    pnpm run build
elif command -v npm &> /dev/null; then
    npm install
    npm run build
else
    echo "⚠️  No package manager found for web dashboard"
fi
cd ..

echo ""
echo "╔══════════════════════════════════════════════════════════════╗"
echo "║                    Setup Complete!                            ║"
echo "╚══════════════════════════════════════════════════════════════╝"
echo ""
echo "🚀 Run the demo:"
echo "   cargo run --release --bin incrlob-demo"
echo ""
echo "🌐 Start the server:"
echo "   cargo run --release --bin incrlob-server"
echo ""
echo "📊 Run benchmarks:"
echo "   cargo run --release --bin incrlob-bench"
echo ""
echo "🔄 Test replay:"
echo "   cargo run --release --bin incrlob-replay"
echo ""
echo "🐍 Use from Python:"
echo "   python -c \"import incrlob; print(incrlob.__version__)\""
echo ""