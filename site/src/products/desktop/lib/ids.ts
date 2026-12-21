let count = 0;

export const nextId = (prefix: string): string => {
  count += 1;
  return `${prefix}-${count}`;
};
