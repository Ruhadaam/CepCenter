export function getColorSwatchStyle(colorName: string): string {
  const c = colorName.trim().toLocaleLowerCase("tr-TR");
  if (c.includes("siyah") || c.includes("gece") || c.includes("uzay")) {
    return "#1e293b";
  }
  if (c.includes("beyaz") || c.includes("yıldız")) {
    return "#f8fafc";
  }
  if (c.includes("doğal") || c.includes("gümüş")) {
    return "#cbd5e1";
  }
  if (c.includes("çöl") || c.includes("altın") || c.includes("kum")) {
    return "#d4b483";
  }
  if (c.includes("titanyum") || c.includes("gri")) {
    return "#94a3b8";
  }
  if (c.includes("mavi") || c.includes("lacivert")) {
    return "#3b82f6";
  }
  if (c.includes("yeşil")) {
    return "#10b981";
  }
  if (c.includes("mor") || c.includes("lila")) {
    return "#8b5cf6";
  }
  if (c.includes("kırmızı") || c.includes("pembe")) {
    return "#f43f5e";
  }
  if (c.includes("sarı") || c.includes("turuncu")) {
    return "#f59e0b";
  }
  return "#6366f1";
}
