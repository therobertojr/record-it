import { useEffect, useState } from "react";
import {
  alterarSenhaOperador,
  estaNoTauri,
  iniciarSessaoOperador,
  listarOperadoresLogin,
  ROTULO_NIVEL,
  terminarSessaoOperador,
  type OperadorLogin,
  type SessaoInfo,
} from "../lib/api";

/**
 * Login — tela de início de sessão do operador (item 0.4,
 * AU-C3/AU-A1/AU-M12).
 *
 * Ao abrir, a app arranca em modo "sem operador": sem sessão,
 * funciona como Visitante (só leitura). O operador é escolhido
 * numa lista e digita a senha (obrigatória se definida — no v1,
 * todos os operadores têm senha). A sessão NÃO persiste entre
 * arranques: o login é feito a cada arranque.
 *
 * Se a sessão vier com `trocarSenha` (ex.: primeiro login do
 * Admin `admin` / `admin123`), a troca é OBRIGATÓRIA antes de
 * operar: este componente mostra só o formulário de troca.
 */

interface Propriedades {
  sessao: SessaoInfo | null;
  aoEntrar: (sessao: SessaoInfo) => void;
  aoSair: () => void;
}

export default function Login({ sessao, aoEntrar, aoSair }: Propriedades) {
  const [operadores, setOperadores] = useState<OperadorLogin[]>([]);
  const [nome, setNome] = useState("");
  const [senha, setSenha] = useState("");
  const [erro, setErro] = useState<string | null>(null);
  const [aEntrar, setAEntrar] = useState(false);
  const [aTrocar, setATrocar] = useState(false);
  const [senhaAtual, setSenhaAtual] = useState("");
  const [senhaNova, setSenhaNova] = useState("");
  const [senhaNova2, setSenhaNova2] = useState("");
  const [erroTroca, setErroTroca] = useState<string | null>(null);

  useEffect(() => {
    if (!estaNoTauri()) return;
    listarOperadoresLogin()
      .then((lista) => {
        setOperadores(lista);
        if (lista.length > 0) setNome(lista[0].nome);
      })
      .catch((e) => setErro(`Não foi possível listar os operadores: ${String(e)}`));
  }, []);

  async function entrar() {
    if (nome.trim() === "" || senha === "") {
      setErro("Escolha o operador e digite a senha.");
      return;
    }
    setErro(null);
    setAEntrar(true);
    try {
      const nova = await iniciarSessaoOperador(nome, senha);
      setSenha("");
      aoEntrar(nova);
    } catch (e) {
      setErro(String(e));
    } finally {
      setAEntrar(false);
    }
  }

  async function sair() {
    try {
      await terminarSessaoOperador();
    } catch {
      /* sair localmente na mesma */
    }
    setATrocar(false);
    aoSair();
  }

  async function trocarSenha() {
    if (!sessao) return;
    if (senhaNova !== senhaNova2) {
      setErroTroca("A senha nova e a confirmação não coincidem.");
      return;
    }
    if (senhaNova.length < 4) {
      setErroTroca("A senha nova tem de ter no mínimo 4 caracteres.");
      return;
    }
    setErroTroca(null);
    try {
      const nova = await alterarSenhaOperador(sessao.nome, senhaAtual, senhaNova);
      setSenhaAtual("");
      setSenhaNova("");
      setSenhaNova2("");
      setATrocar(false);
      aoEntrar(nova);
    } catch (e) {
      setErroTroca(String(e));
    }
  }

  if (!estaNoTauri()) {
    return (
      <p className="dica">
        A correr no navegador (sem Tauri): o login de operadores só funciona dentro da app.
      </p>
    );
  }

  // Troca de senha obrigatória: bloqueia a operação até trocar.
  if (sessao && sessao.trocarSenha) {
    return (
      <section className="painel-login" aria-label="Troca de senha obrigatória">
        <h2>Troque a senha antes de operar</h2>
        <p>
          Operador <strong>{sessao.nome}</strong> ({ROTULO_NIVEL[sessao.nivel]}): a sua senha é
          temporária e tem de ser trocada agora. A senha nova tem de ter no mínimo 4 caracteres.
        </p>
        <label>
          Senha atual
          <input
            type="password"
            value={senhaAtual}
            onChange={(e) => setSenhaAtual(e.target.value)}
            autoComplete="current-password"
          />
        </label>
        <label>
          Senha nova
          <input
            type="password"
            value={senhaNova}
            onChange={(e) => setSenhaNova(e.target.value)}
            autoComplete="new-password"
          />
        </label>
        <label>
          Confirmar a senha nova
          <input
            type="password"
            value={senhaNova2}
            onChange={(e) => setSenhaNova2(e.target.value)}
            autoComplete="new-password"
          />
        </label>
        {erroTroca && <p className="problema aviso">{erroTroca}</p>}
        <button className="primario" onClick={() => void trocarSenha()}>
          Trocar a senha e entrar
        </button>{" "}
        <button onClick={() => void sair()}>Sair</button>
      </section>
    );
  }

  if (sessao) {
    return (
      <div className="sessao-ativa">
        <span>
          Operador: <strong>{sessao.nome}</strong> ({ROTULO_NIVEL[sessao.nivel]})
        </span>{" "}
        <button onClick={() => setATrocar((v) => !v)}>Trocar senha</button>{" "}
        <button onClick={() => void sair()}>Sair</button>
        {aTrocar && (
          <div className="troca-senha">
            <label>
              Senha atual
              <input
                type="password"
                value={senhaAtual}
                onChange={(e) => setSenhaAtual(e.target.value)}
                autoComplete="current-password"
              />
            </label>
            <label>
              Senha nova
              <input
                type="password"
                value={senhaNova}
                onChange={(e) => setSenhaNova(e.target.value)}
                autoComplete="new-password"
              />
            </label>
            <label>
              Confirmar a senha nova
              <input
                type="password"
                value={senhaNova2}
                onChange={(e) => setSenhaNova2(e.target.value)}
                autoComplete="new-password"
              />
            </label>
            {erroTroca && <p className="problema aviso">{erroTroca}</p>}
            <button className="primario" onClick={() => void trocarSenha()}>
              Trocar a senha
            </button>
          </div>
        )}
      </div>
    );
  }

  return (
    <div className="sessao-login">
      <label>
        Operador
        <select value={nome} onChange={(e) => setNome(e.target.value)}>
          {operadores.map((op) => (
            <option key={op.nome} value={op.nome}>
              {op.nome} ({ROTULO_NIVEL[op.nivel]})
            </option>
          ))}
        </select>
      </label>
      <label>
        Senha
        <input
          type="password"
          value={senha}
          onChange={(e) => setSenha(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") void entrar();
          }}
          autoComplete="current-password"
          placeholder="Digite a senha"
        />
      </label>
      <button className="primario" disabled={aEntrar} onClick={() => void entrar()}>
        Entrar
      </button>
      <span className="dica">Sem login, a app funciona só em leitura (Visitante).</span>
      <span className="dica">
        Cada programa tem a sua base de operadores: um operador criado no Play It! ou no
        Make It! não entra aqui. Neste programa ainda não há gestão de operadores — por
        agora, só o Admin inicial pode iniciar sessão.
      </span>
      {erro && <p className="problema aviso">{erro}</p>}
    </div>
  );
}
