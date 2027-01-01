/** Such as `12 MB`. */
export const sizeText = (bytes: number, language: string): string =>
  new Intl.NumberFormat(language, {
    style: 'unit',
    unit: 'megabyte',
    maximumFractionDigits: bytes < 1e6 ? 3 : 0,
  }).format(bytes / 1e6);
