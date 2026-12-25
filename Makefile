.PHONY: dev-server dev-web check build clean

## 本地开发：启动后端（默认 http://127.0.0.1:8090）
dev-server:
	cd server && cargo run

## 本地开发：启动前端（默认 http://localhost:5173，代理 /api 到后端）
dev-web:
	cd web && npm run dev

## 代码检查
check:
	cd server && cargo check
	cd web && npx tsc --noEmit

## 生产构建
build:
	cd web && npm run build
	cd server && cargo build --release

clean:
	cd server && cargo clean
	rm -rf web/dist
