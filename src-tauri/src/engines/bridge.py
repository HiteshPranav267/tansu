"""Tansu <-> Jupyter bridge.

Tansu starts this script with the user's Python. It runs one Jupyter kernel
and talks to Tansu with one JSON object per line:

  in  (stdin):  {"op": "execute", "code": "...", "silent": false} | {"op": "interrupt"} | {"op": "shutdown"}
  out (stdout): {"ev": "ready"|"busy"|"stream"|"data"|"error"|"clear"|"done"|"fatal", ...}

Only the Jupyter messaging protocol is used (jupyter_client), so any kernel works.
"""

import json
import os
import queue
import sys
import threading

KEEP = ("image/png", "image/svg+xml", "text/html", "text/latex", "text/plain",
        "application/vnd.tansu.schematic+svg", "application/vnd.tansu.file+json")
out_lock = threading.Lock()


def send(obj):
    line = json.dumps(obj)
    with out_lock:
        sys.stdout.write(line + "\n")
        sys.stdout.flush()


def main():
    kernel_name, cwd = sys.argv[1], sys.argv[2]
    try:
        from jupyter_client.manager import KernelManager
    except Exception as e:  # noqa: BLE001
        send({"ev": "fatal", "message": f"jupyter_client is not installed ({e})"})
        return

    try:
        km = KernelManager(kernel_name=kernel_name)
        km.start_kernel(cwd=cwd)
        kc = km.client()
        kc.start_channels()
        kc.wait_for_ready(timeout=60)
    except Exception as e:  # noqa: BLE001
        send({"ev": "fatal", "message": f"could not start kernel '{kernel_name}': {e}"})
        return

    info = {}
    try:
        kc.kernel_info()
        reply = kc.get_shell_msg(timeout=10)
        info = reply["content"].get("language_info", {})
    except Exception:  # noqa: BLE001
        pass
    startup = os.environ.get("TANSU_STARTUP", "").strip()
    if startup:
        # Silent: no outputs, no history, no execution count.
        sid = kc.execute(startup, silent=True, store_history=False)
        try:
            while True:
                m = kc.get_iopub_msg(timeout=30)
                if m["parent_header"].get("msg_id") == sid and m["msg_type"] == "status" \
                        and m["content"].get("execution_state") == "idle":
                    break
        except queue.Empty:
            pass
    send({"ev": "ready", "language": info.get("name"), "version": info.get("version")})

    cmds = queue.Queue()

    def reader():
        for line in sys.stdin:
            try:
                msg = json.loads(line)
            except ValueError:
                continue
            if msg.get("op") == "interrupt":
                try:
                    km.interrupt_kernel()
                except Exception as e:  # noqa: BLE001
                    send({"ev": "stream", "name": "stderr", "text": f"interrupt failed: {e}\n"})
            else:
                cmds.put(msg)
        cmds.put(None)  # Tansu closed the pipe: shut down

    threading.Thread(target=reader, daemon=True).start()

    while True:
        msg = cmds.get()
        if msg is None or msg.get("op") == "shutdown":
            break
        if msg.get("op") != "execute":
            continue
        run(km, kc, msg.get("code", ""), bool(msg.get("silent")))

    try:
        kc.stop_channels()
        km.shutdown_kernel(now=True)
    except Exception:  # noqa: BLE001
        pass


def run(km, kc, code, silent=False):
    msg_id = kc.execute(code, silent=silent, store_history=not silent, allow_stdin=False)
    send({"ev": "busy"})
    while True:
        try:
            msg = kc.get_iopub_msg(timeout=0.5)
        except queue.Empty:
            if not km.is_alive():
                send({"ev": "error", "ename": "KernelDied", "evalue": "the kernel stopped", "traceback": []})
                break
            continue
        if msg["parent_header"].get("msg_id") != msg_id:
            continue
        kind, c = msg["msg_type"], msg["content"]
        if kind == "stream":
            send({"ev": "stream", "name": c.get("name", "stdout"), "text": c.get("text", "")})
        elif kind in ("display_data", "execute_result", "update_display_data"):
            data = {k: v for k, v in c.get("data", {}).items() if k in KEEP}
            send({"ev": "data", "data": data, "count": c.get("execution_count")})
        elif kind == "execute_input":
            send({"ev": "count", "count": c.get("execution_count")})
        elif kind == "error":
            send({"ev": "error", "ename": c.get("ename", ""), "evalue": c.get("evalue", ""),
                  "traceback": c.get("traceback", [])})
        elif kind == "clear_output":
            send({"ev": "clear"})
        elif kind == "status" and c.get("execution_state") == "idle":
            break
    send({"ev": "done"})


if __name__ == "__main__":
    os.environ.setdefault("PYTHONIOENCODING", "utf-8")
    main()
