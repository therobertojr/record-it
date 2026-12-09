import { useEffect, useRef, useState } from "react";
import Icone from "./Icone";
import {
  amostrasDescartadas,
  compactarBaseDados,
  dispositivosEntrada,
  escolherPasta,
  estimativaTamanho,
  infoDiretorio,
  iniciarGravacao,
  limparGravacoesAntigas,
  pararGravacao,
  type ConfigGravacao,
} from "../lib/api";

type Fonte = "loopback" | "entrada";
type Formato = "wav" | "mp3" | "aac" | "opus";

const BITRATES = [32, 64, 96, 128, 192, 320];
const CORTES_MINUTOS = [1, 5, 15, 30, 60, 120, 240, 480, 720, 1440];

function rotuloCorte(corte: number): string {
  if (corte < 60) return `${corte} min`;
  if (corte % 60 === 0) return `${corte / 60} h`;
  return `${Math.floor(corte / 60)} h ${corte % 60} min`;
}

/** Estimativa local (mesmo cálculo do backend): bitrate × 3600 / 8. */
function estimativaLocal(bitrate: number): string {
  const mbHora = (bitrate * 1000 * 3600) / 8 / 1_000_000;
  const gbDia = (mbHora * 24) / 1000;
  const mbHoraFmt = mbHora.toFixed(1).replace(".", ",");
  const gbDiaFmt = gbDia.toFixed(2).replace(".", ",");
  return `${mbHoraFmt} MB/hora · ${gbDiaFmt} GB/dia`;
}

function formatarTempo(totalSegundos: number): string {
  const h = Math.floor(totalSegundos / 3600);
  const m = Math.floor((totalSegundos % 3600) / 60);
  const s = totalSegundos % 60;
  const dois = (n: number) => String(n).padStart(2, "0");
  return `${dois(h)}:${dois(m)}:${dois(s)}`;
}

/** Data de hoje na hora local da emissora (nunca UTC: o
 *  `toISOString()` dá a data em UTC e perto da meia-noite cai no
 *  dia errado — AU-A16). */
function hojeISO(): string {
  const d = new Date();
  const dois = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${dois(d.getMonth() + 1)}-${dois(d.getDate())}`;
}

/** No Windows, o loopback WASAPI não é exposto pelo cpal (DOC-C1):
 * a fonte "loopback" é recusada pelo backend e escondida aqui — o
 * caminho Windows é o botão "Gravar mix" do Play It!. Detetado pelo
 * `userAgent` do WebView (o backend continua a ser a guarda real:
 * mesmo que a UI seja contornada, `iniciar` recusa). */
const E_WINDOWS: boolean =
  typeof navigator !== "undefined" &&
  /Windows/i.test(
    navigator.userAgent +
      (typeof navigator.platform === "string" ? ` ${navigator.platform}` : ""),
  );

export default function PainelGravacao({ podeOperar = false }: { podeOperar?: boolean }) {
  // No Windows, a fonte por omissão é "entrada": o loopback está
  // indisponível (DOC-C1) e a opção aparece desativada em baixo.
  const [fonte, setFonte] = useState<Fonte>(E_WINDOWS ? "entrada" : "loopback");
  const [formato, setFormato] = useState<Formato>("mp3");
  const [bitrate, setBitrate] = useState<number>(128);
  const [corte, setCorte] = useState<number>(60);
  const [pasta, setPasta] = useState<string>("Gravacoes");
  const [retencao, setRetencao] = useState<number>(90);
  const [dispositivos, setDispositivos] = useState<string[]>([]);
  const [dispositivo, setDispositivo] = useState<string>("");
  const [dispositivosCarregados, setDispositivosCarregados] =
    useState(false);
  const [erroDispositivos, setErroDispositivos] = useState<string | null>(
    null,
  );

  const [gravando, setGravando] = useState(false);
  const [segundos, setSegundos] = useState(0);
  const [ficheiroAtual, setFicheiroAtual] = useState<string | null>(null);
  // AU-N5/11e: amostras descartadas (anel cheio) durante a gravação —
  // mostrador ao vivo, consultado de 5 em 5 s enquanto se grava.
  const [descartadas, setDescartadas] = useState<number | null>(null);
  const [mensagem, setMensagem] = useState<string | null>(null);
  const [erro, setErro] = useState<string | null>(null);
  const [aProcessar, setAProcessar] = useState(false);
  const [infoPasta, setInfoPasta] = useState<string | null>(null);
  const [infoEstimativa, setInfoEstimativa] = useState<string | null>(null);

  const timerRef = useRef<number | null>(null);

  // Dispositivos de entrada SÓ quando o operador os pede (AU-A14):
  // a enumeração NÃO corre ao abrir a app — num PC sem dispositivo
  // de áudio ou com driver avariado, tocar no WASAPI no arranque
  // podia fechar o programa. Carrega ao abrir o seletor ou no botão
  // "Atualizar"; um erro aqui nunca derruba a app.
  async function carregarDispositivos() {
    setErroDispositivos(null);
    try {
      const lista = await dispositivosEntrada();
      setDispositivos(lista);
      setDispositivosCarregados(true);
    } catch (e) {
      setDispositivos([]);
      setDispositivosCarregados(true);
      setErroDispositivos(
        `Não foi possível listar os dispositivos de entrada: ${String(e)} — a gravação pode continuar com o dispositivo por omissão do sistema.`,
      );
    }
  }

  // Estimativa de tamanho do backend (confirma o cálculo local).
  useEffect(() => {
    estimativaTamanho(bitrate)
      .then((t) => setInfoEstimativa(t))
      .catch(() => setInfoEstimativa(null));
  }, [bitrate]);

  // Informação do diretório (espaço livre + consumo estimado).
  useEffect(() => {
    if (pasta.trim() === "") return;
    const timer = window.setTimeout(() => {
      infoDiretorio(pasta, bitrate)
        .then((t) => setInfoPasta(t))
        .catch((e) => setInfoPasta(`Não foi possível verificar a pasta: ${String(e)}`));
    }, 500);
    return () => window.clearTimeout(timer);
  }, [pasta, bitrate]);

  useEffect(() => {
    if (!gravando) return;
    timerRef.current = window.setInterval(() => {
      setSegundos((s) => s + 1);
    }, 1000);
    return () => {
      if (timerRef.current !== null) window.clearInterval(timerRef.current);
    };
  }, [gravando]);

  // 11e: mostrador ao vivo de amostras descartadas (AU-N5) — de 5 em
  // 5 s enquanto se grava. Um valor > 0 é sinal de perda de áudio
  // (o anel encheu): o operador vê-no em direto, em vez de só no
  // resumo ao parar. Sem gravação, fica a null (não se mostra).
  useEffect(() => {
    if (!gravando) {
      setDescartadas(null);
      return;
    }
    let parado = false;
    const consultar = () => {
      amostrasDescartadas()
        .then((n) => {
          if (!parado) setDescartadas(n);
        })
        .catch(() => {
          /* sem captura, fica o último valor */
        });
    };
    consultar();
    const id = window.setInterval(consultar, 5000);
    return () => {
      parado = true;
      window.clearInterval(id);
    };
  }, [gravando]);

  async function aoIniciar() {
    setErro(null);
    setMensagem(null);
    setAProcessar(true);
    const config: ConfigGravacao = {
      fonte,
      formato,
      bitrate_kbps: bitrate,
      corte_minutos: corte,
      pasta,
      retencao_dias: retencao,
    };
    try {
      const resposta = await iniciarGravacao(
        config,
        dispositivo.trim() === "" ? null : dispositivo,
      );
      setGravando(true);
      setSegundos(0);
      // 11d: o nome do ficheiro vem do backend (nome real, não uma
      // previsão com o relógio do browser — corrida de 1 s do
      // AU-N1 residual corrigida).
      setFicheiroAtual(resposta.ficheiro);
      setMensagem(resposta.mensagem);
    } catch (e) {
      setErro(`Não foi possível iniciar a gravação: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  async function aoParar() {
    setErro(null);
    setAProcessar(true);
    try {
      const resposta = await pararGravacao();
      setGravando(false);
      if (timerRef.current !== null) window.clearInterval(timerRef.current);
      setMensagem(resposta);
    } catch (e) {
      setErro(`Não foi possível parar a gravação: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  async function aoEscolherPasta() {
    try {
      const escolhido = await escolherPasta("Escolher a pasta base das gravações");
      if (escolhido !== null) setPasta(escolhido);
    } catch (e) {
      setErro(`Não foi possível abrir o seletor de pastas: ${String(e)}`);
    }
  }

  async function aoLimparAntigas() {
    if (
      !window.confirm(
        `Apagar as gravações com mais de ${retencao} dia(s) na pasta "${pasta}"? ` +
          `Esta ação apaga ficheiros inteiros e não pode ser desfeita. ` +
          `O segmento em gravação (se houver) nunca é apagado.`,
      )
    ) {
      return;
    }
    setErro(null);
    setAProcessar(true);
    try {
      const resposta = await limparGravacoesAntigas(pasta, retencao, null);
      setMensagem(resposta);
    } catch (e) {
      setErro(`Não foi possível limpar as gravações antigas: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  async function aoCompactar() {
    setErro(null);
    setAProcessar(true);
    try {
      const resposta = await compactarBaseDados(pasta);
      setMensagem(resposta);
    } catch (e) {
      setErro(`Não foi possível compactar a base de dados: ${String(e)}`);
    } finally {
      setAProcessar(false);
    }
  }

  return (
    <section className="painel" aria-label="Painel de gravação">
      <h2>Gravação de censura</h2>
      {!podeOperar && (
        <p className="aviso">
          Só leitura (Visitante): inicie sessão como Operador ou Admin para iniciar/parar a
          gravação, limpar gravações antigas e compactar a base de dados.
        </p>
      )}
      <p className="muted">
        Grava o que foi ao ar, em cortes contínuos, para prova e auditoria
        (guia §6). O ficheiro atual fica em{" "}
        <code>
          {pasta}/{hojeISO()}/
        </code>
        .
      </p>

      <div className="linha-botoes" role="status">
        <span className={`estado ${gravando ? "gravando" : "parado"}`}>
          {gravando ? (
            <>
              <Icone nome="record" tamanho={12} /> GRAVANDO
            </>
          ) : (
            <>
              <Icone nome="stop" tamanho={12} /> PARADO
            </>
          )}
        </span>
        <span className="tempo-decorrido">
          <span className="etiqueta">tempo decorrido</span>
          {formatarTempo(segundos)}
        </span>
      </div>

      {ficheiroAtual && (
        <p>
          Ficheiro atual:{" "}
          <code>
            {pasta}/{ficheiroAtual.slice(0, 10)}/{ficheiroAtual}
          </code>
          {descartadas !== null && (
            <>
              {" · "}
              Amostras descartadas (anel cheio):{" "}
              <strong>{descartadas}</strong>
              {descartadas > 0 ? " — há perda de áudio, verifique a carga do PC." : " — sem perda."}
            </>
          )}
        </p>
      )}

      <div className="grade-campos">
        <div className="campo">
          <label htmlFor="fonte">Fonte</label>
          <select
            id="fonte"
            value={fonte}
            disabled={gravando}
            onChange={(e) => setFonte(e.target.value as Fonte)}
          >
            <option value="loopback" disabled={E_WINDOWS}>
              Loopback / monitor do sistema (prova do ar)
              {E_WINDOWS ? " — indisponível no Windows" : ""}
            </option>
            <option value="entrada">Entrada de áudio (microfone / linha)</option>
          </select>
          {E_WINDOWS && (
            <small>
              No Windows, o loopback WASAPI não é exposto pelo cpal — a
              fonte &ldquo;loopback&rdquo; está indisponível nesta versão.
              Para gravar o que foi ao ar, use o botão &ldquo;Gravar
              mix&rdquo; do Play It! (cap. 7 do manual).
            </small>
          )}
        </div>

        <div className="campo">
          <label htmlFor="dispositivo">Dispositivo de entrada</label>
          <select
            id="dispositivo"
            value={dispositivo}
            disabled={gravando}
            onFocus={() => {
              if (!dispositivosCarregados) void carregarDispositivos();
            }}
            onChange={(e) => setDispositivo(e.target.value)}
          >
            <option value="">Por omissão do sistema</option>
            {dispositivos.map((d) => (
              <option key={d} value={d}>
                {d}
              </option>
            ))}
          </select>
          <small>
            Os dispositivos só são listados quando abre este seletor
            (ou no botão abaixo) — a app não toca no áudio ao arrancar.{" "}
            <button
              type="button"
              className="botao"
              disabled={gravando}
              onClick={() => void carregarDispositivos()}
            >
              Atualizar dispositivos
            </button>
          </small>
          {erroDispositivos && <small>{erroDispositivos}</small>}
        </div>

        <div className="campo">
          <label htmlFor="formato">Formato de entrega</label>
          <select
            id="formato"
            value={formato}
            disabled={gravando}
            onChange={(e) => setFormato(e.target.value as Formato)}
          >
            <option value="wav">WAV (ficheiro de prova, sem conversão)</option>
            <option value="mp3">MP3 (conversão do WAV, via ffmpeg)</option>
            <option value="aac">AAC (conversão do WAV, via ffmpeg)</option>
            <option value="opus">Opus (conversão do WAV, via ffmpeg)</option>
          </select>
        </div>

        <div className="campo">
          <label htmlFor="bitrate">Qualidade (bitrate)</label>
          <select
            id="bitrate"
            value={bitrate}
            disabled={gravando}
            onChange={(e) => setBitrate(Number(e.target.value))}
          >
            {BITRATES.map((b) => (
              <option key={b} value={b}>
                {b} kbps{[64, 128, 320].includes(b) ? " — recomendado" : ""}
              </option>
            ))}
          </select>
          <small>
            <strong>
              Quanto maior a qualidade, maiores os ficheiros.
            </strong>{" "}
            A {bitrate} kbps, o ficheiro de entrega ocupa cerca de{" "}
            {estimativaLocal(bitrate)}. O ficheiro de prova WAV é maior
            (cerca de 635,1 MB/hora). {infoEstimativa ?? ""}
          </small>
        </div>

        <div className="campo">
          <label htmlFor="corte">Corte (split) — a cada {rotuloCorte(corte)}</label>
          <input
            id="corte"
            type="range"
            className="deslizador"
            min={0}
            max={CORTES_MINUTOS.length - 1}
            step={1}
            value={CORTES_MINUTOS.indexOf(corte)}
            disabled={gravando}
            aria-valuetext={`a cada ${rotuloCorte(corte)}`}
            onChange={(e) => setCorte(CORTES_MINUTOS[Number(e.target.value)])}
          />
          <small>{CORTES_MINUTOS.map((c) => rotuloCorte(c)).join(" · ")}</small>
          <small>
            Cada corte fecha o segmento com SHA-256 e abre o seguinte sem
            perder áudio.
          </small>
        </div>

        <div className="campo">
          <label htmlFor="pasta">Pasta base das gravações</label>
          <input
            id="pasta"
            type="text"
            value={pasta}
            disabled={gravando}
            onChange={(e) => setPasta(e.target.value)}
          />
          <small>
            <button
              type="button"
              className="botao"
              disabled={gravando}
              onClick={() => void aoEscolherPasta()}
            >
              Escolher pasta…
            </button>
          </small>
          {infoPasta && <small>{infoPasta}</small>}
        </div>

        <div className="campo">
          <label htmlFor="retencao">Retenção (dias)</label>
          <input
            id="retencao"
            type="number"
            min={1}
            max={3650}
            value={retencao}
            disabled={gravando}
            onChange={(e) => setRetencao(Number(e.target.value))}
          />
          <small>
            A limpeza automática corre ao iniciar a gravação e apaga os
            ficheiros mais antigos que este período (nunca o segmento em
            gravação). A limpeza apaga ficheiros inteiros — nunca edita
            uma gravação.
          </small>
        </div>
      </div>

      <p className="muted">
        O ficheiro de prova é sempre WAV (<code>AAAA-MM-DD_HH-MM-SS_fonte.wav</code>{" "}
        na pasta do dia, com o nome que o backend devolve ao iniciar), com SHA-256 no
        fecho; o formato de entrega é uma conversão do WAV (via ffmpeg). A
        gravação do mix bus interno faz-se no Play It! (botão "Gravar
        mix"); no Windows, o loopback WASAPI não é exposto pelo cpal —
        aí, grave o mix no Play It!.
      </p>

      <div className="linha-botoes">
        {!gravando ? (
          <button
            type="button"
            className="botao botao-rec"
            disabled={aProcessar || !podeOperar}
            title={podeOperar ? undefined : "Só leitura: inicie sessão como Operador ou Admin para gravar."}
            onClick={aoIniciar}
          >
            <Icone nome="record" tamanho={18} />
            Iniciar gravação
          </button>
        ) : (
          <button
            type="button"
            className="botao botao-parar"
            disabled={aProcessar || !podeOperar}
            title={podeOperar ? undefined : "Só leitura: inicie sessão como Operador ou Admin para gravar."}
            onClick={aoParar}
          >
            <Icone nome="stop" tamanho={18} />
            Parar gravação
          </button>
        )}
        <button
          type="button"
          className="botao"
          disabled={aProcessar || !podeOperar}
          onClick={aoLimparAntigas}
          title={
            podeOperar
              ? "Apaga os ficheiros de gravação mais antigos que a retenção definida (nunca o segmento em gravação)"
              : "Só leitura: inicie sessão como Operador ou Admin para limpar gravações."
          }
        >
          Limpar gravações antigas agora
        </button>
        <button
          type="button"
          className="botao"
          disabled={aProcessar || !podeOperar}
          onClick={aoCompactar}
          title={
            podeOperar
              ? "Compacta a base de índice das gravações (radio.db) com VACUUM + ANALYZE"
              : "Só leitura: inicie sessão como Operador ou Admin para compactar."
          }
        >
          Compactar base de dados
        </button>
      </div>

      <div className="aviso">
        <strong>A gravação é prova.</strong> O Record It! não permite editar
        a gravação — nem cortar, nem apagar trechos por dentro da aplicação.
        Se o disco encher, a gravação nova para e avisa; a prova antiga nunca
        é apagada sem confirmação do administrador (guia §6.2 e §6.5).
      </div>

      {mensagem && <div className="resultado ok">{mensagem}</div>}
      {erro && <div className="resultado erro">{erro}</div>}
    </section>
  );
}
