<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Ícone do Breathbar: um anel branco com uma onda de respiração, sobre verde" width="112">

# Breathbar

**Seu Mac está sem fôlego?** O Breathbar fica na barra de menus e conta por quê, em palavras simples.

[**Site e demonstração**](https://guilhermeeng99.github.io/breathbar/pt-BR/) · [Instalar](#install) · [Read in English](README.md)

<a href="https://guilhermeeng99.github.io/breathbar/pt-BR/">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/readme/hero-dark-pt-BR.png">
    <img src="docs/images/readme/hero-light-pt-BR.png" alt="O painel do Breathbar aberto sob a barra de menus, mostrando o Google Chrome com 6,1 GB de memória, ao lado da pergunta: Seu Mac está sem fôlego?" width="900">
  </picture>
</a>

<sub>O painel real do app, com dados inventados.</sub>

</div>

O Breathbar é um app gratuito e de código aberto para macOS, feito para quem só
quer saber:

- **Por que meu Mac está lento agora?** E qual app é o culpado.
- **Estou prestes a ficar sem espaço?** Antes de acontecer, não depois.

O Monitor de Atividade até responde, se você souber ler gráficos de pressão de
memória e 400 nomes de processos misteriosos. O Breathbar lê tudo isso por você.

<a id="install"></a>
## Instalar

Abra o **Terminal** (Aplicativos › Utilitários), cole esta linha e tecle Return:

```sh
curl -fsSL https://raw.githubusercontent.com/guilhermeeng99/breathbar/main/scripts/install.sh | bash
```

Você precisa do **macOS 14 Sonoma ou mais novo**, de um Mac com **Apple silicon**
(M1 ou mais novo) e de uma **conta de administrador**
([não tem uma?](docs/install.pt-BR.md#install)).

[O script](scripts/install.sh) baixa a versão mais recente, confere o checksum e a
assinatura, copia o Breathbar para Aplicativos e abre o app. Se alguma checagem
falhar, ele não instala nada. Ele nunca pede a sua senha.

**Por que não um botão de download?** O Breathbar é gratuito e não tem conta paga
da Apple: é assinado com o certificado do próprio projeto, mas **não é notarizado
pela Apple**. O macOS 27 manda para o Lixo um app assim quando ele foi baixado pelo
navegador ([mais detalhes](docs/architecture/decisions/0011-free-distribution-self-signed.md)).

<a id="manual-install"></a>
<a id="first-launch"></a>
<a id="updates"></a>
<a id="verify"></a>
### Depois disso, e outros jeitos

- **Primeira abertura:** não há ícone no Dock. Procure o Breathbar na barra de menus.
- **Atualizações:** o Breathbar baixa as versões novas sozinho. Quando houver uma
  pronta, clique em **Reiniciar para atualizar** no fim do painel.
- **Algo deu errado?** [O que cada mensagem quer dizer](docs/install.pt-BR.md#install).
- **Sem o script?** [Instale à mão](docs/install.pt-BR.md#manual-install).
- **Quer ter certeza?** [Confira o download](docs/install.pt-BR.md#verify).

## O que ele mostra

| Onde | O que você vê |
| --- | --- |
| **Barra de menus** | Um ícone discreto quando está tudo bem. Muda de forma e cor só quando o Mac está pesado ou o disco está enchendo. |
| **Passar o mouse** | A resposta curta: *"Pesado. Pouca memória: Google Chrome usa 6,1 GB. Disco: 38 GB livres."* |
| **Clicar** | Memória, processador e armazenamento, cada um com o que mais usa. Os processos auxiliares ficam agrupados no app deles, e dá para fechar um app ali mesmo. |
| **Notificações** | Raras e úteis: disco quase cheio, lentidão crítica que não passa, ou um app gastando processador em segundo plano. |

## Princípios

1. **Resposta primeiro, dados depois.** O ícone e o resumo dão o veredito; os números vêm depois.
2. **Interpretar, não despejar números.** "92% de RAM usada" é normal no Mac; o que importa é a *pressão* de memória.
3. **Apps, não processos.** 30 processos "Chrome Helper" são um app só: o Chrome.
4. **Só ações honestas.** Nada de botão falso de "liberar RAM". Nada é apagado automaticamente.
5. **Discreto por padrão, legível sempre.** Letra grande, palavras e formas (nunca só cor), português e inglês.
6. **Privado.** Sem telemetria, sem conta, sem acesso à internet além de checar atualizações.

## Limitações conhecidas

- **O VoiceOver não abre o painel pelo ícone da barra de menus.** O ícone é
  anunciado (ex.: "Breathbar: Pesado — …"), mas acioná-lo não faz nada.
  Alternativa: abra o Breathbar de novo pelo Finder ou pelo Spotlight, o que
  mostra o painel.

## Como é feito

**[Tauri 2](https://tauri.app)** com núcleo em **Rust**, **React 19 + TypeScript +
Tailwind CSS 4 + Zustand** no painel, **Bun + Vite + Vitest** nas ferramentas. Segue
a arquitetura do [Pacebar](https://github.com/ThizeTools/pacebar) / OpenUsage.

Tudo é documentado antes de ser feito. A
[documentação técnica](docs/README.md) fica em inglês, como é padrão em projetos de
código aberto; o app em si tem o português do Brasil como primeiro idioma.

Contribuições são bem-vindas: leia o [CONTRIBUTING.md](CONTRIBUTING.md) (em
inglês). Em resumo, **nada de código sem spec**.

<a id="uninstall"></a>
## Desinstalar

No painel, abra **Ajustes** e desligue **Abrir ao iniciar sessão**. Depois saia do
Breathbar e arraste-o de Aplicativos para o Lixo.
[Como remover também os ajustes e o histórico](docs/install.pt-BR.md#uninstall).

## Licença

[MIT](LICENSE) © 2026 [Guilherme Passos](https://www.linkedin.com/in/guigapassos/).
Projeto independente, sem vínculo com a Apple, o OpenUsage ou o Pacebar.
