import { useEffect, useState } from "react";
import { api, type FileInfo, type Stats } from "../api";
import type { ViewProps } from "../App";
import { count, day, parent, size } from "../util";

function Files({ list, root }: { list: FileInfo[]; root: string }) {
  return <ul className="files">{list.map((f) => <li key={f.path}><span className="size">{size(f.size)}</span><span><b>{f.name}</b><small>{[parent(f.path, root), `changed ${day(f.modified)}`].filter(Boolean).join(", ")}</small></span><button className="text" onClick={() => api.reveal(f.path)}>Show in folder</button></li>)}</ul>;
}
export default function Storage({ folder, run }: ViewProps) {
  const [s, setS] = useState<Stats | null>(null);
  useEffect(() => { run("Measuring…", async () => setS(await api.storage(folder))); }, [folder, run]);
  if (!s) return null;
  if (!s.files) return <div className="empty"><h1>This folder is empty</h1></div>;
  const max = s.byKind[0]?.bytes || 1;
  return (
    <>
      <h1>{size(s.bytes)} in {count(s.files, "file")}</h1>
      <table className="kinds"><caption className="sr">Space used by file type</caption><tbody>{s.byKind.map((k) => <tr key={k.kind}><th scope="row">{k.kind}</th><td className="barcell"><div style={{ width: `${Math.max(0.5, (k.bytes / max) * 100)}%` }} /></td><td>{size(k.bytes)}</td><td>{count(k.files, "file")}</td></tr>)}</tbody></table>
      <div className="two">
        <section><h2>Largest files</h2><Files list={s.largest.slice(0, 15)} root={s.root} /></section>
        <section><h2>Not changed for over a year</h2>{s.stale.length ? <><p>{size(s.staleBytes)} in total. Worth a look before you buy more storage.</p><Files list={s.stale.slice(0, 15)} root={s.root} /></> : <p>Nothing that old here.</p>}</section>
      </div>
    </>
  );
}
