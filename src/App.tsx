import { useState } from "react";
import PainelGravacao from "./components/PainelGravacao";
import LinhaDoTempo from "./components/LinhaDoTempo";
import Relatorios from "./components/Relatorios";

type Aba = "gravacao" | "linha-do-tempo" | "relatorios";

const ABAS: Array<{ id: Aba; rotulo: string }> = [
  { id: "gravacao", rotulo: "Gravação" },
  { id: "linha-do-tempo", rotulo: "Linha do tempo" },
  { id: "relatorios", rotulo: "Relatórios" },
];

export default function App() {
  const [aba, setAba] = useState<Aba>("gravacao");

  return (
    <div className="app">
      <header className="cabecalho">
        <div>
          <h1>Record It! — Gravação de censura e auditoria</h1>
          <p className="muted">
            Prova do que foi ao ar: gravação contínua + log de execução +
            relatórios ECAD e comprovante de anunciante.
          </p>
        </div>
        <span className="selo-rec">
          <span className="bolinha" aria-hidden="true" /> REC • OFFLINE
        </span>
      </header>

      <nav className="abas" aria-label="Secções do Record It!">
        {ABAS.map((item) => (
          <button
            key={item.id}
            type="button"
            className={aba === item.id ? "ativa" : ""}
            aria-pressed={aba === item.id}
            onClick={() => setAba(item.id)}
          >
            {item.rotulo}
          </button>
        ))}
      </nav>

      <main>
        {aba === "gravacao" && <PainelGravacao />}
        {aba === "linha-do-tempo" && <LinhaDoTempo />}
        {aba === "relatorios" && <Relatorios />}
      </main>

      <footer className="rodape muted">
        <p>
          A gravação é prova: o Record It! <strong>não permite editar</strong>{" "}
          a gravação. Cortar um trecho é trabalho de outra ferramenta.
        </p>
        <p>
          O relatório nasce do log de execução do Play It! (fonte da
          verdade), cruzado com o cadastro (ID3 + SHA-256) e com a gravação
          (prova em áudio com timestamp). Ver{" "}
          <code>docs/RELATORIOS.md</code>.
        </p>
      </footer>
    </div>
  );
}
