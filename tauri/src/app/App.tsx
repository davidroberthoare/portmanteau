import { useEffect, useState } from "react";
import { api } from "../api";

export function App() {
  const [info, setInfo] = useState<string>("loading…");
  useEffect(() => {
    api.projectInfo().then((d) => setInfo(JSON.stringify(d)), (e: Error) => setInfo(e.message));
  }, []);
  return <main style={{ padding: 16 }}><h1>Portmanteau</h1><pre>{info}</pre></main>;
}
