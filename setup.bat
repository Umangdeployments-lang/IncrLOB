@echo off
REM IncrLOB Setup Script for Windows
REM Run this script to install dependencies and build the project

echo ╔══════════════════════════════════════════════════════════════╗
echo ║                    IncrLOB Setup v0.1.0                       ║
echo ╚══════════════════════════════════════════════════════════════╝
echo.

REM Check for Rust
where cargo >nul 2>&1
if %errorlevel% neq 0 (
    echo 📦 Rust not found. Installing via rustup...
    curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs -o rustup-init.exe
    rustup-init.exe -y
    call %USERPROFILE%\.cargo\env
    echo ✅ Rust installed
) else (
    echo ✅ Rust found
    rustc --version
)

REM Update Rust
echo 🔄 Updating Rust toolchain...
rustup update stable

REM Install additional components
rustup component add rustfmt clippy

REM Build workspace
echo 🔨 Building IncrLOB workspace...
cargo build --workspace --release

REM Install maturin for Python bindings
echo 🐍 Installing maturin for PyO3...
pip install maturin

REM Build Python package
echo 📦 Building Python package...
cd python\incrlob
maturin develop --release
cd ..\..

REM Build web dashboard
echo 🌐 Building web dashboard...
cd web
if exist pnpm.cmd (
    pnpm install
    pnpm run build
) else if exist npm.cmd (
    npm install
    npm run build
) else (
    echo ⚠️  No package manager found for web dashboard
)
cd ..

echo.
echo ╔══════════════════════════════════════════════════════════════╗
echo ║                    Setup Complete!                            ║
echo ╚══════════════════════════════════════════════════════════════╝
echo.
echo 🚀 Run the demo:
echo    cargo run --release --bin incrlob-demo
echo.
echo 🌐 Start the server:
echo    cargo run --release --bin incrlob-server
echo.
echo 📊 Run benchmarks:
echo    cargo run --release --bin incrlob-bench
echo.
echo 🔄 Test replay:
echo    cargo run --release --bin incrlob-replay
echo.
echo 🐍 Use from Python:
echo    python -c "import incrlob; print(incrlob.__version__)"
echo.
pause