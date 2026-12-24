import { useState } from "react";
import { api, type DuplicateGroup } from "../api";
import type { ViewProps } from "../App";
import { count, day, parent, size } from "../util";

export default function Duplicates({ folder, run, busy, say }: ViewProps) {
  const [groups, setGroups] = useState<DuplicateGroup[] | null>(null);
  const [remove, setRemove] = useState<Set<string>>(new Set());
  const [ask, setAsk] = useState(false);
  const scan = () => run("Comparing file contents. Large folders take a while…", async () => { const g = await api.duplicates(folder); setGroups(g); setRemove(new Set(g.flatMap((x) => x.files.slice(1).map((f) => f.path)))); setAsk(false); });
  const toggle = (g: DuplicateGroup, path: string) => setRemove((s) => { const n = new Set(s); if (n.has(path)) n.delete(path); else if (g.files.filter((f) => !n.has(f.path)).length > 1) n.add(path); else say("One copy always stays."); return n; });
  const bytes = groups?.reduce((t, g) => t + g.size * g.files.filter((f) => remove.has(f.path)).length, 0) ?? 0;

  if (!groups) return <div className="empty"><h1>Find identical files</h1><p>Compares what is inside each file, not just its name. Looks in subfolders too.</p><button className="primary" disabled={!!busy} onClick={scan}>Find duplicates</button></div>;
  if (!groups.length) return <div className="empty"><h1>No duplicates here</h1><p>Every file in this folder is different.</p></div>;
  return (
    <>
      {groups.map((g) => (
        <section className="dupes" key={g.hash}><h2>{count(g.files.length, "identical file")}, {size(g.size)} each</h2>
          <ul>{g.files.map((f) => (
            <li key={f.path}><label><input type="checkbox" checked={remove.has(f.path)} onChange={() => toggle(g, f.path)} /><span><b>{f.name}</b><small>{parent(f.path, folder) || "In the main folder"}, changed {day(f.modified)}</small></span></label><span className={remove.has(f.path) ? "tag bin" : "tag"}>{remove.has(f.path) ? "Recycle Bin" : "Keep"}</span><button className="text" onClick={() => api.reveal(f.path)}>Show in folder</button></li>))}</ul>
        </section>))}
      <div className="bar"><p><strong>{count(remove.size, "file")}</strong> to the Recycle Bin. Frees {size(bytes)} once you empty it.</p>
        {ask ? <><button onClick={() => setAsk(false)}>Cancel</button><button className="danger" disabled={!!busy} onClick={() => run("Moving to the Recycle Bin…", async () => {
          let n = 0;
          for (const g of groups) { const r = g.files.filter((f) => remove.has(f.path)).map((f) => f.path); if (r.length) n += await api.trash(folder, g, r); }
          setGroups(groups.map((g) => ({ ...g, files: g.files.filter((f) => !remove.has(f.path)) })).filter((g) => g.files.length > 1)); setRemove(new Set()); setAsk(false); say(`${count(n, "file")} moved to the Recycle Bin.`);
        })}>Yes, move {count(remove.size, "file")}</button></> : <button className="primary" disabled={!remove.size || !!busy} onClick={() => setAsk(true)}>Move to Recycle Bin</button>}</div>
    </>
  );
}
