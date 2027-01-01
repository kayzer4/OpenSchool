#!/usr/bin/env python3
"""Capture a successful browser sign-in as a credential-free request trace.

Run from the desktop session, sign in inside the opened Chromium window, then
close that window. The output contains methods, redacted paths, form field
names, status codes and content types. It never writes request/response bodies,
cookies, headers carrying credentials, query values or browser storage.
"""

import json
import tempfile
from datetime import datetime, timezone
from pathlib import Path
from urllib.parse import parse_qsl, unquote, urljoin, urlsplit

from playwright.sync_api import TimeoutError as PlaywrightTimeoutError
from playwright.sync_api import Error as PlaywrightError
from playwright.sync_api import sync_playwright


ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "build" / "browser-login-trace.json"
START = "https://diary.e-schools.by/api/v1/admin/auth/login/student"
PUBLIC_PATH_SEGMENTS = {
    "api", "v1", "admin", "auth", "login", "student", "parent", "callback",
    "Account", "Login", "connect", "authorize", "preauthorized", "data_for_login",
}


def safe_url(raw: str) -> dict[str, object]:
    parsed = urlsplit(raw)
    segments = []
    for segment in parsed.path.split("/"):
        value = unquote(segment)
        if value and value not in PUBLIC_PATH_SEGMENTS:
            segments.append("{value}")
        else:
            segments.append(segment)
    return {
        "host": parsed.hostname or "",
        "path": "/".join(segments),
        "query_keys": sorted({name for name, _ in parse_qsl(parsed.query)}),
    }


def body_keys(method: str, content_type: str, body: str | None) -> list[str]:
    if method not in {"POST", "PUT", "PATCH"} or not body:
        return []
    if "application/x-www-form-urlencoded" in content_type:
        return sorted({key for key, _ in parse_qsl(body)})
    if "application/json" in content_type:
        try:
            parsed = json.loads(body)
        except ValueError:
            return []
        return sorted(parsed.keys()) if isinstance(parsed, dict) else []
    return []


def capture() -> None:
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    events: list[dict[str, object]] = []
    pending = {}
    with tempfile.TemporaryDirectory(prefix="openschool-browser-login-") as profile:
        with sync_playwright() as playwright:
            context = playwright.chromium.launch_persistent_context(
                profile,
                executable_path="/usr/bin/chromium",
                headless=False,
                args=["--no-proxy-server"],
            )
            page = context.pages[0] if context.pages else context.new_page()

            def on_request(request) -> None:
                content_type = request.headers.get("content-type", "")
                entry = {
                    "method": request.method,
                    "url": safe_url(request.url),
                    "request_content_type": content_type.split(";", 1)[0],
                    "body_keys": body_keys(request.method, content_type, request.post_data),
                }
                pending[request] = entry
                events.append(entry)

            def on_response(response) -> None:
                entry = pending.get(response.request)
                if entry is None:
                    return
                entry["status"] = response.status
                entry["response_content_type"] = response.headers.get("content-type", "").split(";", 1)[0]
                location = response.headers.get("location")
                if location:
                    entry["redirect"] = safe_url(urljoin(response.url, location))

            def on_failed(request) -> None:
                entry = pending.get(request)
                if entry is not None:
                    entry["network_failed"] = True

            context.on("request", on_request)
            context.on("response", on_response)
            context.on("requestfailed", on_failed)
            print("Войдите в открывшемся Chromium и закройте окно после входа.", flush=True)
            try:
                page.goto(START, wait_until="domcontentloaded", timeout=30000)
                page.wait_for_event("close", timeout=300000)
            except PlaywrightTimeoutError:
                print("Время ожидания истекло; сохраняю собранные запросы.", flush=True)
            except PlaywrightError:
                print("Окно браузера завершилось; сохраняю собранные запросы.", flush=True)
            finally:
                try:
                    context.close()
                except PlaywrightError:
                    # Closing the visible window also closes its persistent context.
                    pass

    OUTPUT.write_text(
        json.dumps(
            {"captured_at": datetime.now(timezone.utc).isoformat(), "requests": events},
            ensure_ascii=False,
            indent=2,
        )
        + "\n"
    )
    print(f"Сохранено {len(events)} запросов: {OUTPUT}", flush=True)


if __name__ == "__main__":
    capture()
