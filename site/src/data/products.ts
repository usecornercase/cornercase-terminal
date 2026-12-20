export type ProductId = 'terminal' | 'desktop' | 'mobile';

export interface Product {
  id: ProductId;
  path: string;
  repo: string;
  name: string;
}

export const DISCORD = 'https://discord.gg/aYqCa4xC4R';

export const PRODUCTS: Product[] = [
  {
    id: 'terminal',
    path: '/',
    repo: 'https://github.com/usecornercase/cornercase-terminal',
    name: 'cornercase',
  },
  {
    id: 'desktop',
    path: '/desktop/',
    repo: 'https://github.com/usecornercase/cornercase-gpui',
    name: 'cornercase gpui',
  },
  {
    id: 'mobile',
    path: '/mobile/',
    repo: 'https://github.com/usecornercase/cornercase-mobile',
    name: 'cornercase remote',
  },
];

export const product = (id: ProductId): Product => PRODUCTS.find((p) => p.id === id) ?? PRODUCTS[0];
