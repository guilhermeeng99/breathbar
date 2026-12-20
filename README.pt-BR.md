# Breathbar

> Seu Mac está sem fôlego? O Breathbar te conta — em palavras simples — direto da barra de menus.

*[Read in English](README.md)*

O Breathbar é um app gratuito e de código aberto para a barra de menus do macOS,
feito para quem só quer saber:

- **Por que meu Mac está lento agora?** — e qual app é o culpado.
- **Estou prestes a ficar sem espaço?** — antes de acontecer, não depois.

O Monitor de Atividade só responde a essas perguntas se você já sabe ler gráficos
de pressão de memória, porcentagens de CPU por núcleo e 400 nomes de processos
misteriosos. O Breathbar faz essa leitura por você e entrega um **veredito**, os
**motivos** e **uma ação honesta**.

> [!NOTE]
> **Status: início do desenvolvimento (M0).** Ainda não há app para baixar. O
> ícone atual é provisório até o definitivo ser desenhado. O projeto está sendo
> construído em público seguindo um [processo guiado por specs](docs/process/spec-driven-development.md).
> Veja o [roadmap](docs/roadmap.md). A primeira versão pública será a
> **v1.0.0**, quando o roadmap inteiro estiver pronto.
>
> O Breathbar será sempre gratuito. As versões sairão no GitHub Releases,
> assinadas com o certificado do próprio projeto, mas **sem notarização da
> Apple**. Por isso, na primeira vez é preciso um passo extra (Ajustes do Sistema
> › Privacidade e Segurança › **Abrir Mesmo Assim**, ou uma instalação de uma
> linha pelo Terminal). Veja o
> [ADR-0011](docs/architecture/decisions/0011-free-distribution-self-signed.md).

## Como vai ser

| Onde | O que você vê |
| --- | --- |
| **Barra de menus** | Um ícone discreto quando está tudo bem. Muda de forma e cor só quando o Mac está pesado ou o disco está enchendo. |
| **Passar o mouse** | Um resumo curto: *"Pesado — pouca memória: o Chrome está usando 6,1 GB · 38 GB livres"* |
| **Clicar** | Um painel com o veredito, até três motivos, os apps que mais usam memória/processador (agrupados por app, com ícone) e o que está ocupando o disco. |
| **Notificações** | Raras e úteis: disco quase cheio, lentidão crítica que não passa, ou um app gastando processador em segundo plano. Nada de spam. |

## Princípios

1. **Resposta primeiro, dados depois.** Toda tela começa com uma frase, não com um gráfico.
2. **Interpretar, não despejar números.** "92% de RAM usada" é normal no Mac; o que importa é a *pressão* de memória.
3. **Apps, não processos.** 30 processos "Chrome Helper" são um app só: o Chrome.
4. **Só ações honestas.** Nada de botão falso de "liberar RAM". Nada é apagado automaticamente.
5. **Discreto por padrão, legível sempre.** Letra grande, palavras + formas (nunca só cor), português e inglês.
6. **Privado.** Sem telemetria, sem conta, sem acesso à internet além de checar atualizações.

## Tecnologia

Segue a arquitetura do [Pacebar](https://github.com/ThizeTools/pacebar) / OpenUsage:
**Tauri 2 + Rust** no núcleo, **React 19 + TypeScript + Tailwind 4 + Zustand** na
interface, **Bun + Vite + Vitest** nas ferramentas. Requer **macOS 14 ou mais novo,
Apple Silicon**.

## Documentação

A documentação técnica fica em inglês (padrão de projetos open source) e começa no
[índice](docs/README.md). O app em si terá português do Brasil como primeiro idioma.

## Limitações conhecidas

- **O VoiceOver ainda não abre o painel pelo ícone da barra de menus.** O ícone é
  anunciado como "Breathbar", mas acioná-lo não faz nada. Alternativa: abra o
  Breathbar de novo pelo Finder ou pelo Spotlight, o que mostra o painel.
  Previsto para a M1.
- O ícone do app e o da barra de menus são provisórios até o design definitivo.

## Licença

[MIT](LICENSE) © 2026 Guilherme Passos. Projeto independente, sem vínculo com a
Apple, o OpenUsage ou o Pacebar.
