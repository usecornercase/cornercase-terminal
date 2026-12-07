import { EXAMPLE } from '../stats/model';
import returnsPage from '../../assets/demo/returns-page.png';

export type Tree = { [name: string]: string | Tree };

export interface Picture {
  format: string;
  width: number;
  height: number;
  bytes: number;
  src: string;
}

const PNG = '\u0089PNG\r\n\u001a\n\u0000\u0000\u0000\rIHDR';
const RETURNS_PAGE_PNG = `${PNG}returns-page`;

const PICTURES = new Map<string, Picture>([[RETURNS_PAGE_PNG, { format: 'PNG', width: returnsPage.width, height: returnsPage.height, bytes: 31762, src: returnsPage.src }]]);

export const picture = (content: string | undefined): Picture | null => (content?.startsWith(PNG) ? (PICTURES.get(content) ?? null) : null);

export const ADDRESS_RS = `use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Address {
    pub lines: Vec<String>,
    pub city: String,
    pub postcode: String,
}

impl Address {
    pub fn first_line(&self) -> &str {
        self.lines.first().unwrap()
    }
}
`;

export const ADDRESS_FIXED_RS = `use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Address {
    pub lines: Vec<String>,
    pub city: String,
    pub postcode: String,
}

impl Address {
    pub fn first_line(&self) -> Option<&str> {
        self.lines.first().map(String::as_str)
    }
}
`;

export const RETURNS_FIXED_RS = `mod address;

use axum::{Json, Router, http::StatusCode, routing::post};

pub use address::Address;

pub fn routes() -> Router {
    Router::new().route("/returns", post(create))
}

async fn create(Json(address): Json<Address>) -> Result<String, StatusCode> {
    let line = address.first_line().ok_or(StatusCode::UNPROCESSABLE_ENTITY)?;
    Ok(format!("label for {line}"))
}
`;

export const RETURNS_TESTS_RS = `use super::Address;

#[test]
fn empty_address_is_rejected() {
    let address = Address { lines: vec![], city: "Lyon".into(), postcode: "69001".into() };
    assert_eq!(address.first_line(), None);
}
`;

export const THEME_RS = `pub enum Theme {
    Light,
    Dark,
}

impl Theme {
    pub fn background(&self) -> &'static str {
        match self {
            Theme::Light => "#ffffff",
            Theme::Dark => "#0e0d14",
        }
    }
}
`;

export const RETURNS_RS = `mod address;

use axum::{Json, Router, routing::post};

pub use address::Address;

pub fn routes() -> Router {
    Router::new().route("/returns", post(create))
}

async fn create(Json(address): Json<Address>) -> String {
    format!("label for {}", address.first_line())
}
`;

const WEB_SHOP: Tree = {
  'Cargo.toml': `[package]
name = "web-shop"
version = "0.5.0"
edition = "2024"

[dependencies]
axum = "0.8"
serde = { version = "1", features = ["derive"] }
tokio = { version = "1", features = ["full"] }
`,
  'README.md': `# web-shop

The storefront and returns service.

## Running

    cargo run
`,
  '.worktreeinclude': '.env\n',
  '.gitignore': '.env\ntarget/\n',
  '.env': 'DATABASE_URL=postgres://localhost/web_shop\n',
  docs: {
    'returns-page.png': RETURNS_PAGE_PNG,
  },
  src: {
    'main.rs': `mod checkout;
mod returns;
mod theme;

#[tokio::main]
async fn main() {
    let app = returns::routes().merge(checkout::routes());
    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
`,
    'checkout.rs': `use axum::Router;

pub fn routes() -> Router {
    Router::new()
}
`,
    'theme.rs': THEME_RS,
    returns: {
      'mod.rs': RETURNS_RS,
      'address.rs': ADDRESS_RS,
    },
  },
};

const ORDERS_API: Tree = {
  'package.json': '{ "name": "orders-api", "version": "2.1.0", "type": "module" }\n',
  'README.md': '# orders-api\n\nPublic API for orders and returns.\n',
  src: {
    'server.ts': `import { createServer } from 'node:http';

export const port = 8080;

createServer((req, res) => {
  res.writeHead(200, { 'content-type': 'application/json' });
  res.end(JSON.stringify({ ok: true, path: req.url }));
}).listen(port);
`,
    'orders.ts': 'export const orders = new Map<string, number>();\n',
  },
};

const BLOG: Tree = {
  'package.json': '{ "name": "blog", "version": "1.0.0", "type": "module" }\n',
  'astro.config.mjs': "import { defineConfig } from 'astro/config';\n\nexport default defineConfig({ site: 'https://ana.dev' });\n",
  src: {
    pages: { 'index.astro': "---\nconst posts = await Astro.glob('../content/posts/*.md');\n---\n<ul>{posts.map((p) => <li>{p.frontmatter.title}</li>)}</ul>\n" },
    content: { posts: { 'worktrees.md': '---\ntitle: One worktree per task\n---\n\nHow I keep one agent per branch.\n' } },
  },
};

const DOTFILES: Tree = {
  '.zshrc': 'export EDITOR=nvim\nalias g=git\n',
  '.gitconfig': '[user]\n\tname = Ana\n[init]\n\tdefaultBranch = main\n',
  nvim: { 'init.lua': 'vim.o.number = true\nvim.o.relativenumber = true\n' },
};

const MOBILE_APP: Tree = {
  'package.json': '{ "name": "mobile-app", "version": "0.3.0" }\n',
  'App.tsx': 'export default function App() {\n  return null;\n}\n',
};

const PAYMENTS: Tree = {
  'package.json': '{ "name": "payments", "version": "1.4.0", "type": "module" }\n',
  'README.md': '# payments\n\nCharges, refunds and the Stripe webhooks.\n',
  src: {
    'charge.ts': `export interface Charge {
  id: string;
  amount: number;
  currency: string;
}

export const charges = new Map<string, Charge>();
`,
    'webhooks.ts': `import { charges } from './charge';

export function onEvent(type: string, id: string): void {
  if (type === 'charge.refunded') charges.delete(id);
}
`,
  },
};

const PLAYGROUND: Tree = { 'scratch.txt': 'hello\n' };

export const TREES: Record<string, Tree> = {
  'web-shop': WEB_SHOP,
  'orders-api': ORDERS_API,
  blog: BLOG,
  dotfiles: DOTFILES,
  'mobile-app': MOBILE_APP,
  payments: PAYMENTS,
  playground: PLAYGROUND,
};

export const FOLDERS: Record<string, { repo: boolean; tree: Tree }> = {
  'web-shop': { repo: true, tree: WEB_SHOP },
  'orders-api': { repo: true, tree: ORDERS_API },
  blog: { repo: true, tree: BLOG },
  dotfiles: { repo: true, tree: DOTFILES },
  'mobile-app': { repo: true, tree: MOBILE_APP },
  payments: { repo: true, tree: PAYMENTS },
  playground: { repo: false, tree: PLAYGROUND },
};

export const COMMITS: Record<string, [string, string, string][]> = {
  'web-shop': [
    ['b1b91ec', 'Release 0.5.0', '3 days ago'],
    ['d12e736', 'Explain how to run it', '12 days ago'],
    ['6b14f1e', 'Start the returns service', '3 weeks ago'],
  ],
  'orders-api': [
    ['4f2a9c1', 'Paginate orders', '2 days ago'],
    ['91c03de', 'Initial API', '6 weeks ago'],
  ],
  blog: [
    ['a91f0c2', 'Publish the post on worktrees', '5 days ago'],
    ['3c0e7d1', 'Set up Astro', '2 months ago'],
  ],
  dotfiles: [
    ['e4b2a90', 'Move to nvim', '1 month ago'],
    ['0f1d3c8', 'Initial dotfiles', '1 year ago'],
  ],
  'mobile-app': [['5d8c1aa', 'Initial app', '3 weeks ago']],
  payments: [
    ['c7d21f3', 'Retry failed webhooks', '4 days ago'],
    ['2a90b4e', 'Start the payments service', '2 months ago'],
  ],
};

export type SourceId = 'github' | 'gitlab' | 'shortcut' | 'linear' | 'jira' | 'plane' | 'asana';

export interface Issue {
  source: SourceId;
  number: number;
  key: string;
  title: string;
  labels: string[];
  state: string;
  author: string;
  age: string;
  url: string;
  body: string;
  mine: boolean;
  closed?: boolean;
  projects?: string[];
}

const BODY_482 = `When a customer starts a return without an address line, the returns page crashes with a 500.

## Steps to reproduce

1. Open a delivered order
2. Click **Start a return**
3. Clear the address and submit

## Expected

A validation error: *Enter the first line of your address*.

## Logs

\`\`\`rust
thread 'tokio-runtime-worker' panicked at src/returns/address.rs:12:33:
called \`Option::unwrap()\` on a \`None\` value
\`\`\`

- [ ] Answer 422 instead of panicking
- [ ] Add a test with an empty \`lines\` array`;

const gh = (number: number, title: string, labels: string[], author: string, age: string, body: string, mine = false): Issue => ({
  source: 'github',
  number,
  key: `#${number}`,
  title,
  labels,
  state: 'open',
  author,
  age,
  url: `https://github.com/acme/web-shop/issues/${number}`,
  body,
  mine,
});

export const ISSUES: Issue[] = [
  gh(482, 'Returns page crashes on empty address', ['bug'], 'ana', '3d', BODY_482, true),
  gh(479, 'Dark mode for the checkout', ['feature', 'design'], 'luis', '5d', 'The checkout ignores `prefers-color-scheme`.\n\n## Scope\n\n- Use the `Theme` from `src/theme.rs`\n- Keep the brand purple on both themes'),
  gh(476, 'Refund emails show the wrong currency', ['bug'], 'marta', '8d', 'Refunds for orders paid in EUR are announced in USD.'),
  gh(471, 'Add Apple Pay to the checkout', ['feature'], 'ana', '15d', 'Behind a feature flag first.', true),
  gh(468, 'Flaky test: returns::label_is_printed', ['ci'], 'luis', '22d', 'Fails about once in twenty runs on CI.'),
  gh(455, 'Rate-limit the public returns endpoint', ['security'], 'marta', '1mo', 'Ten requests per minute per IP is plenty.'),
  {
    source: 'gitlab',
    number: 36,
    key: '#36',
    title: 'Cache the product images at the edge',
    labels: ['performance'],
    state: 'open',
    author: 'marta',
    age: '2d',
    url: 'https://gitlab.com/acme/web-shop/-/issues/36',
    body: 'Product pages spend most of their time loading images.\n\n- [ ] Serve them with a long `Cache-Control`\n- [ ] Purge on upload',
    mine: true,
  },
  {
    source: 'gitlab',
    number: 41,
    key: '#41',
    title: 'Track abandoned carts',
    labels: ['analytics'],
    state: 'open',
    author: 'luis',
    age: '6d',
    url: 'https://gitlab.com/acme/web-shop/-/issues/41',
    body: 'Send an event when a cart with items is left for an hour.',
    mine: false,
  },
  {
    source: 'shortcut',
    number: 48,
    key: 'sc-48',
    title: 'Dark mode',
    labels: [],
    state: 'In Review',
    author: 'luis',
    age: '2mo',
    url: 'https://app.shortcut.com/acme/story/48',
    body: 'Ship dark mode on every page, starting with the checkout.',
    mine: false,
  },
  {
    source: 'shortcut',
    number: 52,
    key: 'sc-52',
    title: 'Gift cards at checkout',
    labels: ['payments'],
    state: 'Ready',
    author: 'ana',
    age: '6d',
    url: 'https://app.shortcut.com/acme/story/52',
    body: 'Accept gift card codes next to coupons.',
    mine: true,
  },
  {
    source: 'linear',
    number: 123,
    key: 'ENG-123',
    title: 'Speed up the order history query',
    labels: ['performance'],
    state: 'In Progress',
    author: 'marta',
    age: '1d',
    url: 'https://linear.app/acme/issue/ENG-123',
    body: 'The query takes 900 ms for customers with many orders. Add an index on `(customer_id, created_at)`.',
    mine: true,
  },
  {
    source: 'linear',
    number: 131,
    key: 'ENG-131',
    title: 'Split payments between two cards',
    labels: ['payments'],
    state: 'Todo',
    author: 'luis',
    age: '4d',
    url: 'https://linear.app/acme/issue/ENG-131',
    body: 'Customers want to pay part with a gift card and the rest with a card.',
    mine: false,
  },
  {
    source: 'jira',
    number: 77,
    key: 'SHOP-77',
    title: 'Show the return label as a QR code',
    labels: ['returns'],
    state: 'In Progress',
    author: 'marta',
    age: '2d',
    url: 'https://acme.atlassian.net/browse/SHOP-77',
    body: 'Customers without a printer should be able to show a QR code at the drop-off point.\n\n- [ ] Generate the code from the label id\n- [ ] Add it to the confirmation email',
    mine: true,
  },
  {
    source: 'jira',
    number: 81,
    key: 'SHOP-81',
    title: 'Translate the returns page into Spanish',
    labels: ['i18n'],
    state: 'To Do',
    author: 'luis',
    age: '9d',
    url: 'https://acme.atlassian.net/browse/SHOP-81',
    body: 'Every string of the returns flow goes through `t()`; the **es** catalogue is missing.',
    mine: false,
  },
  {
    source: 'plane',
    number: 14,
    key: 'WEB-14',
    title: 'Add a sitemap to the storefront',
    labels: ['seo'],
    state: 'In Progress',
    author: 'ana',
    age: '3d',
    url: 'https://app.plane.so/acme/browse/WEB-14/',
    body: 'Search engines should find every product page.\n\n- [ ] Generate `sitemap.xml` at build time\n- [ ] Link it from `robots.txt`',
    mine: true,
  },
  {
    source: 'plane',
    number: 19,
    key: 'WEB-19',
    title: 'Show stock levels on the product page',
    labels: ['feature'],
    state: 'Backlog',
    author: 'luis',
    age: '1w',
    url: 'https://app.plane.so/acme/browse/WEB-19/',
    body: 'Say *Only 3 left* when the stock is low.',
    mine: false,
  },
  {
    source: 'asana',
    number: 1205551234567801,
    key: 'SHOP-23',
    title: 'Offer gift wrapping at checkout',
    labels: ['feature'],
    state: 'In progress',
    author: 'ana',
    age: '2d',
    url: 'https://app.asana.com/1/1200/project/1201/task/1205551234567801',
    body: 'A checkbox on the payment step.\n\n- [ ] Add the **gift wrap** price to the total\n- [ ] Print it on the packing slip',
    mine: true,
    projects: ['1201'],
  },
  {
    source: 'asana',
    number: 1205551234567890,
    key: '1205551234567890',
    title: 'Fix the empty cart message',
    labels: [],
    state: 'To do',
    author: 'luis',
    age: '5d',
    url: 'https://app.asana.com/1/1200/project/1201/task/1205551234567890',
    body: 'It says *undefined items* when the cart is empty.',
    mine: false,
    projects: ['1201'],
  },
];

export interface PullCheck {
  name: string;
  workflow: string;
  outcome: 'passed' | 'failed' | 'running' | 'skipped';
}

export interface Pull {
  branch: string;
  number: number;
  title: string;
  checks: PullCheck[];
}

const job = (name: string, outcome: PullCheck['outcome'], workflow = 'CI'): PullCheck => ({ name, workflow, outcome });

export const PULLS: Pull[] = [
  {
    branch: 'feat/dark-mode',
    number: 483,
    title: 'Dark mode for the checkout',
    checks: [job('test (ubuntu-latest)', 'running'), job('test (macos-latest)', 'running'), job('lint', 'passed')],
  },
  {
    branch: 'feat/gift-cards',
    number: 485,
    title: 'Pay with a gift card at checkout',
    checks: [
      job('test (ubuntu-latest)', 'failed'),
      job('test (macos-latest)', 'passed'),
      job('lint', 'passed'),
      job('preview', 'passed', ''),
      job('deploy', 'skipped', 'Pages'),
    ],
  },
];

export const STACK = { number: 484, layers: [485, 483] };

export const AGENT_ACCOUNTS: Record<string, string[]> = { claude: ['home', 'work'] };

export const accountLabel = (account: string): string => account || 'System';

export const AGENTS: [string, string][] = [
  ['claude', 'claude'],
  ['codex', 'codex'],
  ['gemini', 'gemini'],
  ['opencode', 'opencode'],
  ['grok', 'grok'],
  ['cursor', 'cursor-agent'],
  ['copilot', 'copilot'],
  ['vibe', 'vibe'],
  ['amp', 'amp'],
  ['droid', 'droid'],
  ['pi', 'pi'],
  ['qwen', 'qwen'],
  ['kimi', 'kimi'],
  ['cline', 'cline'],
  ['goose', 'goose'],
  ['aider', 'aider'],
];

export const MODES: Record<string, [string, string][]> = {
  claude: [
    ['accept edits', '--permission-mode acceptEdits'],
    ['auto', '--permission-mode auto'],
    ['plan', '--permission-mode plan'],
    ['skip permissions (dangerous)', '--dangerously-skip-permissions'],
  ],
  codex: [
    ['read only', '--sandbox read-only'],
    ['workspace write', '--sandbox workspace-write'],
    ['no sandbox, no approvals (dangerous)', '--dangerously-bypass-approvals-and-sandbox'],
  ],
  gemini: [
    ['auto edit', '--approval-mode auto_edit'],
    ['plan', '--approval-mode plan'],
    ['yolo (dangerous)', '--yolo'],
  ],
  opencode: [
    ['plan', '--agent plan'],
    ['auto (dangerous)', '--auto'],
  ],
  grok: [
    ['accept edits', '--permission-mode acceptEdits'],
    ['auto', '--permission-mode auto'],
    ['always approve (dangerous)', '--always-approve'],
  ],
  cursor: [
    ['plan', '--mode plan'],
    ['ask', '--mode ask'],
    ['auto review', '--auto-review'],
    ['run everything (dangerous)', '--force'],
  ],
  copilot: [
    ['plan', '--mode plan'],
    ['autopilot', '--mode autopilot'],
    ['allow all (dangerous)', '--allow-all'],
  ],
  vibe: [
    ['ask', '--agent ask'],
    ['smart approve', '--agent smart-approve'],
    ['auto-approve (dangerous)', '--agent auto-approve'],
  ],
};

export interface UsageWindow {
  label: string;
  percent: number;
  severity: 'normal' | 'warning' | 'critical';
  resets: string;
}

export interface UsageSection {
  agent: string;
  plan: string;
  windows: UsageWindow[];
}

export const USAGE: UsageSection[] = [
  {
    agent: 'Claude Code',
    plan: 'max',
    windows: [
      { label: 'session (5h)', percent: 34, severity: 'normal', resets: 'resets in 2h 14m' },
      { label: 'week', percent: 81, severity: 'warning', resets: 'resets in 3d 4h' },
      { label: 'week · Opus', percent: 12, severity: 'normal', resets: 'resets in 3d 4h' },
    ],
  },
  {
    agent: 'Codex',
    plan: 'plus',
    windows: [
      { label: 'session (5h)', percent: 22, severity: 'normal', resets: 'resets in 3h 41m' },
      { label: 'week', percent: 9, severity: 'normal', resets: 'resets in 5d 6h' },
    ],
  },
];

export const STATS = EXAMPLE;
