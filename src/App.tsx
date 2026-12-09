import { useEffect, useState } from "react";
import PainelGravacao from "./components/PainelGravacao";
import LinhaDoTempo from "./components/LinhaDoTempo";
import Relatorios from "./components/Relatorios";
import ArquivoGravacoes from "./components/ArquivoGravacoes";
import Login from "./components/Login";
import SeletorTema from "./components/SeletorTema";
import Icone, { type NomeIcone } from "./components/Icone";
import {
  escolherPasta,
  estaNoTauri,
  sessaoOperadorAtual,
  type SessaoInfo,
} from "./lib/api";

type Aba = "gravacao" | "linha-do-tempo" | "relatorios" | "arquivo";

/** Chave da pasta base guardada em `localStorage` (H9): o mesmo
 * padrão de persistência do tema — por app e por máquina. */
const CHAVE_PASTA_BASE = "record-it:pasta-base";

/** Pasta base guardada do arranque anterior (ou "" no primeiro). */
function carregarPastaBaseGuardada(): string {
  try {
    return window.localStorage.getItem(CHAVE_PASTA_BASE) ?? "";
  } catch {
    return "";
  }
}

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

  // H9: a pasta base da rádio (log do dia e relatórios) é pedida no
  // primeiro arranque, fica guardada entre arranques e é a mesma na
  // Linha do Tempo e nos Relatórios — antes, cada aba tinha a sua e
  // perdia-se ao fechar a app, sem aviso.
  const [pastaBase, setPastaBase] = useState(carregarPastaBaseGuardada);
  useEffect(() => {
    try {
      if (pastaBase.trim() === "") {
        window.localStorage.removeItem(CHAVE_PASTA_BASE);
      } else {
        window.localStorage.setItem(CHAVE_PASTA_BASE, pastaBase);
      }
    } catch {
      /* sem localStorage: a pasta base vale só nesta sessão */
    }
  }, [pastaBase]);

  return (
    <div className="app">
      <header className="cabecalho">
        <div>
          <h1>Record It! — Gravação de censura e auditoria</h1>
          <p className="muted">
            Prova do que foi ao ar: gravação contínua + log de execução +
            relatórios CSV de veiculações a partir do log (com hash do
            ficheiro). O comprovante completo de anunciante é trabalho
            futuro.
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
        {pastaBase.trim() === "" && (
          <p className="aviso">
            Primeiro arranque: escolha a pasta base da rádio para ler o log do dia e gerar
            relatórios — sem ela, a Linha do Tempo e os Relatórios não têm de onde ler o log.
            A escolha fica guardada para os próximos arranques.{" "}
            <button
              type="button"
              className="botao"
              onClick={async () => {
                const escolhida = await escolherPasta("Escolher a pasta base da rádio");
                if (escolhida) setPastaBase(escolhida);
              }}
            >
              Escolher pasta base…
            </button>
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
            {aba === "linha-do-tempo" && (
              <LinhaDoTempo pastaBase={pastaBase} aoMudarPastaBase={setPastaBase} />
            )}
            {aba === "relatorios" && (
              <Relatorios pastaBase={pastaBase} aoMudarPastaBase={setPastaBase} />
            )}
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
          verdade), cruzado com o cadastro (ID3 + SHA-256). Nenhum
          relatório desta versão cruza o log com a gravação: o
          comprovante completo (cliente + ficheiro de gravação +
          timestamp) é trabalho futuro. Ver{" "}
          <code>docs/RELATORIOS.md</code>.
        </p>
      </footer>
    </div>
  );
}
