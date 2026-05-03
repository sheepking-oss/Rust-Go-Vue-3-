@echo off
setlocal enabledelayedexpansion

echo ================================================
echo   高频量化交易系统 - 一键启动脚本
echo ================================================
echo.

set SCRIPT_DIR=%~dp0
cd /d "%SCRIPT_DIR%"

echo [1/4] 检查环境...
where cargo >nul 2>&1
if %errorlevel% neq 0 (
    echo [警告] Cargo (Rust) 未在 PATH 中找到，需要手动启动 Rust 撮合引擎
    set RUST_AVAILABLE=0
) else (
    echo [OK] Rust/Cargo 已就绪
    set RUST_AVAILABLE=1
)

where go >nul 2>&1
if %errorlevel% neq 0 (
    echo [警告] Go 未在 PATH 中找到，需要手动启动 Go API 网关
    set GO_AVAILABLE=0
) else (
    echo [OK] Go 已就绪
    set GO_AVAILABLE=1
)

where node >nul 2>&1
if %errorlevel% neq 0 (
    echo [错误] Node.js 未在 PATH 中找到
    exit /b 1
) else (
    echo [OK] Node.js 已就绪
)
echo.

echo [2/4] 启动 Rust 撮合引擎...
if %RUST_AVAILABLE%==1 (
    start "Rust Matching Engine" cmd /k "cd /d %SCRIPT_DIR%\matching-engine && cargo run --release"
    echo [OK] Rust 撮合引擎已启动 (端口: 8080, 8081)
) else (
    echo [手动] 请在 matching-engine 目录执行: cargo run --release
)
echo.

echo [3/4] 启动 Go API 网关...
if %GO_AVAILABLE%==1 (
    start "Go API Gateway" cmd /k "cd /d %SCRIPT_DIR%\api-gateway && go run main.go"
    echo [OK] Go API 网关已启动 (端口: 8000)
) else (
    echo [手动] 请在 api-gateway 目录执行: go run main.go
)
echo.

echo [4/4] 启动 Vue3 交易终端...
cd /d "%SCRIPT_DIR%\trading-terminal"
if not exist "node_modules" (
    echo [信息] 正在安装依赖...
    call npm install
)
start "Vue3 Trading Terminal" cmd /k "cd /d %SCRIPT_DIR%\trading-terminal && npm run dev"
echo [OK] Vue3 交易终端已启动 (端口: 3000)
echo.

echo ================================================
echo   所有服务已启动！
echo ================================================
echo.
echo 服务端口:
echo   - Rust 撮合引擎 WebSocket: ws://localhost:8080
echo   - Rust 撮合引擎 API:       http://localhost:8081
echo   - Go API 网关:              http://localhost:8000
echo   - Vue3 交易终端:            http://localhost:3000
echo.
echo 访问链接:
echo   - 交易终端: http://localhost:3000
echo   - API 文档: http://localhost:8000/api/v1/health
echo.
echo 按任意键退出此脚本（服务将继续运行）...
pause >nul
