import { TilesetForm } from "../components/TilesetForm";

export default function TilesScreen({ reachable }: { reachable: boolean }) {
  return <TilesetForm reachable={reachable} />;
}
