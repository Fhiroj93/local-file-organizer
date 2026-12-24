import { useEffect, useState } from "react";
import { api, type Run } from "../api";
import type { ViewProps } from "../App";
import { base, count, size } from "../util";

export default function History({ run, busy, say }: ViewProps) {
  const [runs, setRuns] = useState<Run[] | null>(null);
  useEffect(() => { run("Loading…", async () => setRuns(await api.history())); }, [run]);
  if (!runs) return null;
  if (!runs.length) return <div className="empty"><h1>No clean-ups yet</h1><p>Each one is listed here and can be undone, even after a restart.</p></div>;
  return (
    <ul className="history">{runs.map((r) => (
      <li key={r.id}><div><b>{new Date(r.at).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}</b><small>{count(r.files, "file")}, {size(r.bytes)}, in {r.root}</small></div>
        {r.undone ? <span className="tag">Undone</span> : <button disabled={!!busy} onClick={() => run("Putting files back…", async () => { const o = await api.undo(r.id); setRuns(await api.history()); say(`${count(o.moved, "file")} put back.${o.failed.length ? ` ${o.failed.length} could not be restored: ${o.failed.slice(0, 3).map((f) => base(f.path)).join(", ")}` : ""}`); })}>Undo</button>}</li>))}</ul>
  );
}
