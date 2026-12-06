import { useEffect, useState } from "react";
import { api } from "../api";

export function App() {
  const [info, setInfo] = useState<string>("loading…");
  useEffect(() => {
    api.projectInfo().then((r) => setInfo(r.ok ? JSON.stringify(r.data) : r.message));
  }, []);
  return <main style={{ padding: 16 }}><h1>Portmanteau</h1><pre>{info}</pre></main>;
}
