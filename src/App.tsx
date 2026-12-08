import { useState } from "react";
import PainelGravacao from "./components/PainelGravacao";
import LinhaDoTempo from "./components/LinhaDoTempo";
import Relatorios from "./components/Relatorios";
import ArquivoGravacoes from "./components/ArquivoGravacoes";
import SeletorTema from "./components/SeletorTema";
import Icone, { type NomeIcone } from "./components/Icone";

type Aba = "gravacao" | "linha-do-tempo" | "relatorios" | "arquivo";

const ABAS: Array<{ id: Aba; rotulo: string; icone: NomeIcone }> = [
  { id: "gravacao", rotulo: "Gravação", icone: "mic" },
  { id: "linha-do-tempo", rotulo: "Linha do tempo", icone: "schedule" },
  { id: "relatorios", rotulo: "Relatórios", icone: "assessment" },
  { id: "arquivo", rotulo: "Arquivo", icone: "folder" },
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
        <div className="cabecalho-acoes">
          <SeletorTema />
          <span className="selo-rec">
            <span className="bolinha" aria-hidden="true" /> REC • OFFLINE
          </span>
        </div>
      </header>

      <nav className="abas" role="tablist" aria-label="Secções do Record It!">
        {ABAS.map((item) => (
          <button
            key={item.id}
            type="button"
            role="tab"
            className={`aba ${aba === item.id ? "ativa" : ""}`}
            aria-selected={aba === item.id}
            onClick={() => setAba(item.id)}
          >
            <Icone nome={item.icone} tamanho={18} />
            {item.rotulo}
          </button>
        ))}
      </nav>

      <main>
        {aba === "gravacao" && <PainelGravacao />}
        {aba === "linha-do-tempo" && <LinhaDoTempo />}
        {aba === "relatorios" && <Relatorios />}
        {aba === "arquivo" && <ArquivoGravacoes />}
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
