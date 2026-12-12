import { useState } from "react";
import { TilesetForm } from "../components/TilesetForm";
import { MethodsRow } from "../components/MethodCard";

export default function TilesScreen({ reachable }: { reachable: boolean }) {
  const [method, setMethod] = useState<string | null>(null);
  return (
    <>
      <MethodsRow screen="tiles" selected={method} onSelect={setMethod} />
      <TilesetForm reachable={reachable} />
    </>
  );
}
