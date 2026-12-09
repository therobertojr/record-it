import { useEffect, useState } from "react";
import PainelGravacao from "./components/PainelGravacao";
import LinhaDoTempo from "./components/LinhaDoTempo";
import Relatorios from "./components/Relatorios";
import ArquivoGravacoes from "./components/ArquivoGravacoes";
import Login from "./components/Login";
import SeletorTema from "./components/SeletorTema";
import Icone, { type NomeIcone } from "./components/Icone";
import {
  estaNoTauri,
  sessaoOperadorAtual,
  type SessaoInfo,
} from "./lib/api";

type Aba = "gravacao" | "linha-do-tempo" | "relatorios" | "arquivo";

const ABAS: Array<{ id: Aba; rotulo: string; icone: NomeIcone }> = [
  { id: "gravacao", rotulo: "Gravação", icone: "mic" },
  { id: "linha-do-tempo", rotulo: "Linha do tempo", icone: "schedule" },
  { id: "relatorios", rotulo: "Relatórios", icone: "assessment" },
  { id: "arquivo", rotulo: "Arquivo", icone: "folder" },
];

export default function App() {
  const [aba, setAba] = useState<Aba>("gravacao");

  // Login de operadores (item 0.4, AU-C3/AU-A1): a app arranca em
  // modo "sem operador" (sessão `null` = Visitante, só leitura —
  // relatórios e Arquivo). A sessão NÃO persiste entre arranques.
  const [sessao, setSessao] = useState<SessaoInfo | null>(null);
  useEffect(() => {
    if (!estaNoTauri()) return;
    sessaoOperadorAtual()
      .then((s) => setSessao(s))
      .catch(() => setSessao(null));
  }, []);
  const podeOperar = sessao !== null && sessao.nivel !== "visitante";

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
        <Login sessao={sessao} aoEntrar={setSessao} aoSair={() => setSessao(null)} />
        {!sessao && estaNoTauri() && (
          <p className="aviso">
            A funcionar como Visitante (só leitura): inicie sessão como Operador ou Admin para
            gravar, limpar gravações antigas e compactar a base de dados. Relatórios e Arquivo
            continuam disponíveis.
          </p>
        )}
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
        {sessao?.trocarSenha ? (
          <p className="aviso">
            Troque a senha temporária no painel de login, acima, antes de operar. A gravação e a
            gestão ficam bloqueadas enquanto a senha não for trocada.
          </p>
        ) : (
          <>
            {aba === "gravacao" && <PainelGravacao podeOperar={podeOperar} />}
            {aba === "linha-do-tempo" && <LinhaDoTempo />}
            {aba === "relatorios" && <Relatorios />}
            {aba === "arquivo" && <ArquivoGravacoes />}
          </>
        )}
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
