import { useState } from "react";
import Icone from "./Icone";
import {
  PERSONALIZACAO_PADRAO,
  TEMAS_EMBUTIDOS,
  aplicarTema,
  carregarPreferencia,
  guardarPreferencia,
  reporPadroes,
  type PersonalizacaoTema,
  type PreferenciaTema,
  type TemaId,
} from "../lib/tema";

/**
 * Papéis Material que o operador pode personalizar (ver
 * `src/lib/tema.ts` e `docs/TEMA.md`). Não são cores avulsas sem
 * nome: cada campo é um papel Material com o seu significado na
 * interface.
 */
const CAMPOS_COR: Array<{
  chave: keyof PersonalizacaoTema;
  rotulo: string;
  descricao: string;
}> = [
  {
    chave: "primary",
    rotulo: "Primary",
    descricao: "Cor principal — botões preenchidos, seleção, foco",
  },
  {
    chave: "secondary",
    rotulo: "Secondary",
    descricao: "Cor secundária — botões tonais",
  },
  {
    chave: "surface",
    rotulo: "Surface",
    descricao: "Superfície — painéis e cartões",
  },
  {
    chave: "surfaceContainer",
    rotulo: "Surface container",
    descricao: "Contentor de superfície — fundo da aplicação",
  },
  {
    chave: "onSurface",
    rotulo: "On surface",
    descricao: "Texto sobre a superfície",
  },
  {
    chave: "error",
    rotulo: "Error / REC",
    descricao: "Estado “no ar” (REC) e erro — fica vermelho",
  },
];

/**
 * Seletor de tema no cabeçalho.
 *
 * Temas embutidos (Material Design 3, papéis primary/secondary/
 * tertiary/surface/error — ver `docs/TEMA.md`) + "Personalizar
 * cores": o operador escolhe os papéis Material, com
 * pré-visualização imediata (cada mudança aplica-se logo e mostra-se
 * na amostra) e reposição dos padrões. A escolha persiste em
 * `localStorage` (ver `src/lib/tema.ts`).
 */
export default function SeletorTema() {
  const [pref, setPref] = useState<PreferenciaTema>(() =>
    carregarPreferencia(),
  );
  const [editorAberto, setEditorAberto] = useState(false);
  const [mostrarPreVisualizacao, setMostrarPreVisualizacao] = useState(true);

  function mudarPreferencia(nova: PreferenciaTema) {
    setPref(nova);
    aplicarTema(nova.id, nova.personalizado);
    guardarPreferencia(nova);
  }

  function aoEscolherTema(id: TemaId) {
    mudarPreferencia({ ...pref, id });
    if (id !== "personalizado") setEditorAberto(false);
  }

  function aoMudarCor(chave: keyof PersonalizacaoTema, valor: string) {
    mudarPreferencia({
      id: "personalizado",
      personalizado: { ...pref.personalizado, [chave]: valor },
    });
  }

  function aoRepor() {
    const padrao = reporPadroes();
    setPref(padrao);
    setEditorAberto(false);
  }

  return (
    <div className="seletor-tema">
      <div className="seletor-tema-linha">
        <label htmlFor="tema">Tema</label>
        <select
          id="tema"
          value={pref.id}
          onChange={(e) => aoEscolherTema(e.target.value as TemaId)}
          title="Tema da interface — o claro é o padrão"
        >
          {TEMAS_EMBUTIDOS.map((tema) => (
            <option key={tema.id} value={tema.id} title={tema.descricao}>
              {tema.rotulo}
            </option>
          ))}
          <option value="personalizado">Personalizado</option>
        </select>
        <button
          type="button"
          className="botao botao-tonal botao-pequeno"
          aria-expanded={editorAberto}
          onClick={() => {
            if (!editorAberto && pref.id !== "personalizado") {
              mudarPreferencia({ ...pref, id: "personalizado" });
            }
            setEditorAberto((aberto) => !aberto);
          }}
        >
          <Icone nome="palette" tamanho={18} />
          Personalizar cores
        </button>
      </div>

      {editorAberto && (
        <div className="editor-cores" role="group" aria-label="Personalizar cores do tema">
          <p className="muted">
            Papéis de cor Material Design 3 — as mudanças aplicam-se
            logo. O papel <em>error</em> é o estado "no ar" (REC) e
            fica vermelho por defeito.
          </p>

          <label className="interruptor">
            <input
              type="checkbox"
              checked={mostrarPreVisualizacao}
              onChange={(e) => setMostrarPreVisualizacao(e.target.checked)}
            />
            <span className="trilho" aria-hidden="true">
              <span className="polegar" />
            </span>
            Mostrar pré-visualização
          </label>

          {mostrarPreVisualizacao && (
            <div
              className="pre-visualizacao"
              aria-label="Pré-visualização do tema"
            >
              <p className="pre-visualizacao-titulo">Pré-visualização</p>
              <div className="linha-botoes">
                <span className="botao botao-filled botao-pequeno">
                  Botão preenchido
                </span>
                <span className="botao botao-tonal botao-pequeno">
                  Botão tonal
                </span>
                <span className="botao botao-pequeno">Botão com contorno</span>
                <span className="etiqueta-tipo musica">Música</span>
                <span className="estado gravando">
                  <Icone nome="record" tamanho={12} /> GRAVANDO
                </span>
              </div>
              <p className="muted">
                Texto de exemplo sobre a superfície, com{" "}
                <span className="link-exemplo">um link</span> em primary.
              </p>
            </div>
          )}

          <div className="grade-cores">
            {CAMPOS_COR.map(({ chave, rotulo, descricao }) => (
              <div className="campo-cor" key={chave}>
                <label htmlFor={`cor-${chave}`} title={descricao}>
                  {rotulo}
                </label>
                <span className="entrada-cor">
                  <input
                    id={`cor-${chave}`}
                    type="color"
                    value={pref.personalizado[chave]}
                    title={descricao}
                    onChange={(e) => aoMudarCor(chave, e.target.value)}
                  />
                  <code>{pref.personalizado[chave]}</code>
                </span>
              </div>
            ))}
          </div>
          <div className="linha-botoes">
            <button
              type="button"
              className="botao botao-pequeno"
              onClick={() =>
                mudarPreferencia({
                  id: "personalizado",
                  personalizado: { ...PERSONALIZACAO_PADRAO },
                })
              }
            >
              <Icone nome="refresh" tamanho={16} />
              Repor cores do tema claro
            </button>
            <button
              type="button"
              className="botao botao-pequeno"
              onClick={aoRepor}
            >
              <Icone nome="refresh" tamanho={16} />
              Repor padrões (tema claro)
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
