import { useState } from "react";
import Icone from "./Icone";
import {
  calcularHash,
  descarregarTexto,
  escolherPasta,
  lerLogDoDiaCsv,
  relatorioAuditoriaCsvDoLog,
  relatorioEcadCsvDoLog,
  relatorioMusicasDoLog,
  relatorioSpotsDoLog,
} from "../lib/api";

/**
 * Relatórios (guia §6.4).
 *
 * - Relatório de auditoria agregado por ficheiro (CSV): a partir do
 *   log do Play It!, uma linha por ficheiro com nome, título/artista
 *   (ID3 do cadastro), código, número de veiculações, primeira e
 *   última veiculação e a lista de horários. É o relatório de
 *   auditoria da emissora (decisão de 08/12/2026).
 * - Relatórios por execução em CSV (músicas, spots): uma linha por
 *   veiculação, para conferência na planilha. O relatório de spots
 *   ("Spots veiculados (CSV)") prova as veiculações com o hash do
 *   ficheiro — mas NÃO tem cliente nem ficheiro de gravação.
 *
 * O comprovante de anunciante completo (cliente + ficheiro de
 * gravação + timestamp + SHA-256 da gravação) é TRABALHO FUTURO:
 * exige cruzar o log com os contratos e com as gravações, e o log
 * ainda não tem cliente nem ficheiro de gravação (C1/C11, bateria
 * v0.2.0-beta.1). Os botões que geravam CSV a partir de dados de
 * exemplo inventados foram REMOVIDOS — nenhum relatório desta tela
 * inventa dados. Ver o manual §15.3.
 *
 * A exportação `.exp` está **em pausa** por decisão da emissora
 * (08/12/2026) e não aparece nesta tela: o relatório de auditoria é
 * o CSV simples. O código de validação do `.exp` continua guardado
 * no `radio-core` para o dia em que a emissora voltar a precisar
 * dele — ver `docs/RELATORIOS.md`.
 *
 * Todos os relatórios desta tela nascem do log de execução do Play
 * It! (`PlayLog` do radio-core): sem log, não há relatório.
 */

/**
 * A pasta base da rádio vem da App (H9): é pedida no primeiro
 * arranque, fica guardada entre arranques e é a mesma da Linha do
 * Tempo — antes, cada aba tinha a sua e perdia-se ao fechar a app.
 */
export default function Relatorios({
  pastaBase,
  aoMudarPastaBase,
}: {
  pastaBase: string;
  aoMudarPastaBase: (pasta: string) => void;
}) {
  const [resultado, setResultado] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aProcessar, setAProcessar] = useState(false);
  const [caminhoHash, setCaminhoHash] = useState(
    "Gravacoes/2026-12-08/2026-12-08_06-00-00_mix.mp3",
  );
  const [hashResultado, setHashResultado] = useState<string | null>(null);
  const [logCsv, setLogCsv] = useState("");
  const [ultimoRelatorioLog, setUltimoRelatorioLog] = useState<string | null>(
    null,
  );
  const [nomeRelatorioLog, setNomeRelatorioLog] = useState("relatorio.csv");

  async function correr<T>(fn: () => Promise<T>, aoOk: (v: T) => void) {
    setErro(null);
    setResultado(null);
    setAProcessar(true);
    try {
      const valor = await fn();
      aoOk(valor);
    } catch (e) {
      setErro(`Falha ao gerar o relatório: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  return (
    <section className="painel" aria-label="Relatórios">
      <h2>Relatórios</h2>
      <p className="muted">
        Todos os relatórios nascem do log de execução do Play It! (fonte da
        verdade), cruzado com o cadastro (ID3 + SHA-256). Nenhum
        relatório desta versão cruza o log com a gravação.
        A secção "Relatórios a partir do log do Play It!" lê o CSV do log
        diretamente. Nada nesta tela inventa dados: sem log, não há
        relatório.
      </p>

      <div className="aviso">
        <strong>Relatório de auditoria:</strong> o relatório da
        emissora é o CSV simples — uma linha por ficheiro, com nome,
        título/artista, código, número de veiculações e horários (ver{" "}
        <code>docs/RELATORIOS.md</code> §2). A exportação{" "}
        <code>.exp</code> está em pausa por decisão da emissora
        (08/12/2026) e não é oferecida nesta tela.
      </div>

      <h3>Relatórios a partir do log do Play It!</h3>
      <p className="muted">
        Por omissão, lê o CSV diário de hoje a partir da pasta base da
        rádio (<code>Logs/log-AAAA-MM-DD.csv</code>, gravado pelo Play
        It! em append). A colagem manual continua disponível como
        alternativa — log de outro dia, ou de outra máquina.
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="relatorios-pasta-base">Pasta base da rádio</label>
          <input
            id="relatorios-pasta-base"
            type="text"
            value={pastaBase}
            onChange={(e) => aoMudarPastaBase(e.target.value)}
            placeholder="~/Radio  (ex.: /home/operador/Radio)"
          />
          <small>
            <button
              type="button"
              className="botao"
              onClick={async () => {
                const escolhida = await escolherPasta(
                  "Escolher a pasta base da rádio",
                );
                if (escolhida) aoMudarPastaBase(escolhida);
              }}
            >
              Escolher pasta…
            </button>{" "}
            <button
              type="button"
              className="botao botao-filled"
              disabled={aProcessar || pastaBase.trim() === ""}
              onClick={() =>
                correr(() => lerLogDoDiaCsv(pastaBase), (texto) => {
                  setLogCsv(texto);
                  const linhas = texto.trim().split("\n").length - 1;
                  setResultado(
                    `Log de hoje lido da pasta base: ${linhas} ${linhas === 1 ? "entrada" : "entradas"}. Gere o relatório abaixo.`,
                  );
                })
              }
            >
              Ler o log de hoje
            </button>
          </small>
        </div>
      </div>
      <p className="muted">
        Ou cole aqui o CSV do log de execução do Play It! (comando{" "}
        <code>motor_log_csv</code>) ou o conteúdo de{" "}
        <code>fixtures/log-exemplo.csv</code>. O relatório nasce do log
        (fonte da verdade); sem cadastro, usa os títulos/artistas do
        próprio log e assinala a divergência só quando há cadastro para
        cruzar (o índice do acervo chega com o Registrar).
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="log-csv">Log de execução (CSV do Play It!)</label>
          <textarea
            id="log-csv"
            rows={6}
            value={logCsv}
            onChange={(e) => setLogCsv(e.target.value)}
            placeholder="started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason"
          />
        </div>
      </div>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao botao-filled"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioAuditoriaCsvDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-auditoria.csv");
              setResultado(
                `Relatório de auditoria agregado por ficheiro (CSV):\n\n${texto}`,
              );
            })
          }
        >
          Auditoria por ficheiro (CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioMusicasDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-musicas.csv");
              setResultado(`Relatório de músicas (a partir do log):\n\n${texto}`);
            })
          }
        >
          Músicas (CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioSpotsDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-spots.csv");
              setResultado(`Relatório de spots (a partir do log):\n\n${texto}`);
            })
          }
        >
          Spots veiculados (CSV)
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || logCsv.trim() === ""}
          onClick={() =>
            correr(() => relatorioEcadCsvDoLog(logCsv), (texto) => {
              setUltimoRelatorioLog(texto);
              setNomeRelatorioLog("relatorio-musicas-execucao.csv");
              setResultado(
                `Relatório de músicas por execução (CSV):\n\n${texto}`,
              );
            })
          }
        >
          Músicas por execução (CSV)
        </button>
        {ultimoRelatorioLog && (
          <button
            type="button"
            className="botao"
            onClick={() =>
              descarregarTexto(
                nomeRelatorioLog,
                ultimoRelatorioLog,
                "text/csv;charset=utf-8",
              )
            }
          >
            <Icone nome="download" tamanho={18} />
            Descarregar .csv
          </button>
        )}
      </div>

      <h3>Comprovante de anunciante — trabalho futuro</h3>
      <p className="muted">
        O comprovante completo (cliente + ficheiro de gravação +
        timestamp dentro do ficheiro + SHA-256 da gravação) ainda não
        existe: exige cruzar o log de execução com os contratos e com
        as gravações, e o log ainda não tem cliente nem ficheiro de
        gravação. O relatório <strong>"Spots veiculados (CSV)"</strong>{" "}
        acima prova as veiculações com o hash do ficheiro — mas sem
        cliente, por isso não é um comprovante para enviar ao
        anunciante. Ver o manual §15.3.
      </p>
      <p className="muted">
        Comprovante em PDF — também por fazer: falta decidir a
        biblioteca de geração de PDF e o layout do documento. Ver{" "}
        <code>docs/RELATORIOS.md</code>.
      </p>

      <h3>Auditoria de ficheiro — SHA-256 + MD5</h3>
      <p className="muted">
        Calcula os dois hashes de um ficheiro. O SHA-256 é o hash de
        auditoria; o MD5 serve só para compatibilidade e deteção de
        duplicados — nunca como prova de integridade.
      </p>
      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="caminho-hash">Caminho do ficheiro</label>
          <input
            id="caminho-hash"
            type="text"
            value={caminhoHash}
            onChange={(e) => setCaminhoHash(e.target.value)}
          />
        </div>
      </div>
      <div className="linha-botoes">
        <button
          type="button"
          className="botao"
          disabled={aProcessar}
          onClick={() =>
            correr(() => calcularHash(caminhoHash), ([sha256, md5]) => {
              setHashResultado(
                `SHA-256: ${sha256}\nMD5:     ${md5}`,
              );
              setResultado(
                `SHA-256: ${sha256}\nMD5:     ${md5}`,
              );
            })
          }
        >
          Calcular SHA-256 + MD5
        </button>
      </div>
      {hashResultado && (
        <div className="resultado ok">{hashResultado}</div>
      )}

      {resultado && <div className="resultado ok">{resultado}</div>}
      {erro && <div className="resultado erro">{erro}</div>}
    </section>
  );
}
