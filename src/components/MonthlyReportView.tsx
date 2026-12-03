import { useMemo } from "react";
import { CalendarRange, TrendingDown, TrendingUp } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";
import {
  formatCurrency,
  formatDate,
  formatMonthLabel,
  formatNumber,
} from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";

export function MonthlyReportView() {
  const phones = usePhoneStore((s) => s.phones);
  const summary = usePhoneStore((s) => s.summary);
  const history = usePhoneStore((s) => s.history);
  const selectedMonth = usePhoneStore((s) => s.selectedMonth);
  const setSelectedMonth = usePhoneStore((s) => s.setSelectedMonth);
  const openDetailDialog = usePhoneStore((s) => s.openDetailDialog);

  const monthLabel = formatMonthLabel(selectedMonth);

  const purchasedThisMonth = useMemo(
    () =>
      phones
        .filter((p) => p.purchasedAt.slice(0, 7) === selectedMonth)
        .sort((a, b) => b.purchasedAt.localeCompare(a.purchasedAt)),
    [phones, selectedMonth],
  );

  const soldThisMonth = useMemo(
    () =>
      phones
        .filter(
          (p) =>
            p.status === "SOLD" && (p.soldAt ?? "").slice(0, 7) === selectedMonth,
        )
        .sort((a, b) => (b.soldAt ?? "").localeCompare(a.soldAt ?? "")),
    [phones, selectedMonth],
  );

  const brandBreakdown = useMemo(() => {
    const map = new Map<string, { count: number; cost: number }>();
    for (const phone of phones) {
      if (phone.status !== "IN_STOCK") continue;
      const prev = map.get(phone.brand) ?? { count: 0, cost: 0 };
      map.set(phone.brand, {
        count: prev.count + 1,
        cost: prev.cost + phone.purchasePrice,
      });
    }
    return Array.from(map.entries())
      .map(([brand, stats]) => ({ brand, ...stats }))
      .sort((a, b) => b.cost - a.cost);
  }, [phones]);

  const profitMargin =
    summary.soldRevenue > 0
      ? (summary.monthlyProfit / summary.soldRevenue) * 100
      : 0;

  return (
    <div className="space-y-5">
      <Card>
        <CardHeader>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <CardTitle className="flex items-center gap-2 text-base">
              <span className="flex size-7 items-center justify-center rounded-lg bg-indigo-100 text-indigo-600 dark:bg-indigo-950/60 dark:text-indigo-300">
                <CalendarRange className="size-4" />
              </span>
              {monthLabel} Özeti
            </CardTitle>
            <Badge
              variant={summary.monthlyProfit < 0 ? "destructive" : "secondary"}
              className={
                summary.monthlyProfit >= 0 && summary.soldCount > 0
                  ? "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400"
                  : undefined
              }
            >
              {summary.monthlyProfit >= 0 ? (
                <TrendingUp className="size-3.5" />
              ) : (
                <TrendingDown className="size-3.5" />
              )}
              %{profitMargin.toFixed(1)}
            </Badge>
          </div>
        </CardHeader>
        <CardContent>
          <div className="grid grid-cols-2 gap-3.5 sm:grid-cols-5">
            <div className="rounded-xl border border-indigo-200/60 bg-indigo-50/45 p-3.5 dark:border-indigo-800/40 dark:bg-indigo-950/20">
              <div className="text-xs text-muted-foreground">Alınan</div>
              <div className="mt-1 text-lg font-bold text-foreground tabular-nums">
                {formatNumber(summary.purchasedCount)} adet
              </div>
              <div className="text-xs text-muted-foreground tabular-nums">
                {formatCurrency(summary.purchasedTotal)}
              </div>
            </div>

            <div className="rounded-xl border border-sky-200/60 bg-sky-50/45 p-3.5 dark:border-sky-800/40 dark:bg-sky-950/20">
              <div className="text-xs text-muted-foreground">Satılan</div>
              <div className="mt-1 text-lg font-bold text-foreground tabular-nums">
                {formatNumber(summary.soldCount)} adet
              </div>
              <div className="text-xs text-muted-foreground tabular-nums">
                {formatCurrency(summary.soldRevenue)}
              </div>
            </div>

            <div className="rounded-xl border bg-muted/40 p-3.5">
              <div className="text-xs text-muted-foreground">Maliyet</div>
              <div className="mt-1 text-lg font-bold tabular-nums">
                {formatCurrency(summary.soldCost)}
              </div>
            </div>

            <div className="rounded-xl border border-emerald-200/60 bg-emerald-50/45 p-3.5 dark:border-emerald-800/40 dark:bg-emerald-950/20">
              <div className="text-xs text-muted-foreground">Net Kâr</div>
              <div
                className={`mt-1 text-lg font-bold tabular-nums ${
                  summary.soldCount === 0
                    ? "text-foreground"
                    : summary.monthlyProfit < 0
                      ? "text-destructive"
                      : "text-emerald-700 dark:text-emerald-400"
                }`}
              >
                {summary.monthlyProfit > 0 ? "+" : ""}
                {formatCurrency(summary.monthlyProfit)}
              </div>
            </div>

            <div className="rounded-xl border border-amber-200/60 bg-amber-50/45 p-3.5 dark:border-amber-800/40 dark:bg-amber-950/20">
              <div className="text-xs text-muted-foreground">Kalan Stok</div>
              <div className="mt-1 text-lg font-bold tabular-nums">
                {formatNumber(summary.remainingStockCount)} adet
              </div>
              <div className="text-xs text-muted-foreground tabular-nums">
                {formatCurrency(summary.remainingStockCost)}
              </div>
            </div>
          </div>
        </CardContent>
      </Card>

      <div className="grid grid-cols-1 gap-5 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <CardHeader>
            <CardTitle className="text-sm font-semibold">
              Satışlar ({soldThisMonth.length})
            </CardTitle>
          </CardHeader>
          <CardContent>
            <div className="max-h-96 overflow-y-auto rounded-xl border">
              <Table>
                <TableHeader className="bg-secondary/45">
                  <TableRow className="hover:bg-transparent">
                    <TableHead>Cihaz</TableHead>
                    <TableHead>Tarih</TableHead>
                    <TableHead className="text-right">Alış</TableHead>
                    <TableHead className="text-right">Satış</TableHead>
                    <TableHead className="text-right">Kâr</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {soldThisMonth.length === 0 ? (
                    <TableRow className="hover:bg-transparent">
                      <TableCell
                        colSpan={5}
                        className="h-20 text-center text-xs text-muted-foreground"
                      >
                        Kayıt yok
                      </TableCell>
                    </TableRow>
                  ) : (
                    <>
                      {soldThisMonth.map((p) => {
                        const sale = p.salePrice ?? 0;
                        const profit = sale - p.purchasePrice;
                        return (
                          <TableRow
                            key={p.id}
                            onClick={() => openDetailDialog(p)}
                            className="cursor-pointer transition-colors duration-150 hover:bg-indigo-50/55 dark:hover:bg-indigo-950/25"
                          >
                            <TableCell className="font-medium text-foreground">
                              {p.brand} {p.model}
                            </TableCell>
                            <TableCell className="text-xs text-muted-foreground tabular-nums">
                              {formatDate(p.soldAt)}
                            </TableCell>
                            <TableCell className="text-right text-xs text-muted-foreground tabular-nums">
                              {formatCurrency(p.purchasePrice)}
                            </TableCell>
                            <TableCell className="text-right text-xs font-medium tabular-nums">
                              {formatCurrency(sale)}
                            </TableCell>
                            <TableCell
                              className={`text-right text-xs font-semibold tabular-nums ${
                                profit < 0
                                  ? "text-destructive"
                                  : "text-emerald-700 dark:text-emerald-400"
                              }`}
                            >
                              {profit > 0 ? "+" : ""}
                              {formatCurrency(profit)}
                            </TableCell>
                          </TableRow>
                        );
                      })}
                      <TableRow className="bg-secondary/50 font-semibold hover:bg-secondary/50">
                        <TableCell colSpan={2}>Toplam</TableCell>
                        <TableCell className="text-right text-xs tabular-nums">
                          {formatCurrency(summary.soldCost)}
                        </TableCell>
                        <TableCell className="text-right text-xs tabular-nums">
                          {formatCurrency(summary.soldRevenue)}
                        </TableCell>
                        <TableCell
                          className={`text-right text-xs tabular-nums ${
                            summary.monthlyProfit < 0
                              ? "text-destructive"
                              : "text-emerald-700 dark:text-emerald-400"
                          }`}
                        >
                          {summary.monthlyProfit > 0 ? "+" : ""}
                          {formatCurrency(summary.monthlyProfit)}
                        </TableCell>
                      </TableRow>
                    </>
                  )}
                </TableBody>
              </Table>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle className="text-sm font-semibold">
              Stok Dağılımı
            </CardTitle>
          </CardHeader>
          <CardContent>
            <div className="max-h-96 overflow-y-auto rounded-xl border">
              <Table>
                <TableHeader className="bg-secondary/45">
                  <TableRow className="hover:bg-transparent">
                    <TableHead>Marka</TableHead>
                    <TableHead className="text-right">Adet</TableHead>
                    <TableHead className="text-right">Maliyet</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {brandBreakdown.length === 0 ? (
                    <TableRow className="hover:bg-transparent">
                      <TableCell
                        colSpan={3}
                        className="h-20 text-center text-xs text-muted-foreground"
                      >
                        Kayıt yok
                      </TableCell>
                    </TableRow>
                  ) : (
                    brandBreakdown.map((item) => (
                      <TableRow key={item.brand}>
                        <TableCell className="font-medium">
                          {item.brand}
                        </TableCell>
                        <TableCell className="text-right font-medium tabular-nums">
                          {item.count}
                        </TableCell>
                        <TableCell className="text-right text-xs tabular-nums">
                          {formatCurrency(item.cost)}
                        </TableCell>
                      </TableRow>
                    ))
                  )}
                </TableBody>
              </Table>
            </div>
          </CardContent>
        </Card>
      </div>

      <Card>
        <CardHeader>
          <CardTitle className="text-sm font-semibold">
            Alımlar ({purchasedThisMonth.length})
          </CardTitle>
        </CardHeader>
        <CardContent>
          <div className="max-h-96 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader className="bg-secondary/45">
                <TableRow className="hover:bg-transparent">
                  <TableHead>Cihaz</TableHead>
                  <TableHead>Tarih</TableHead>
                  <TableHead className="text-right">Alış</TableHead>
                  <TableHead className="text-right">Durum</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {purchasedThisMonth.length === 0 ? (
                  <TableRow className="hover:bg-transparent">
                    <TableCell
                      colSpan={4}
                      className="h-20 text-center text-xs text-muted-foreground"
                    >
                      Kayıt yok
                    </TableCell>
                  </TableRow>
                ) : (
                  purchasedThisMonth.map((p) => (
                    <TableRow
                      key={p.id}
                      onClick={() => openDetailDialog(p)}
                      className="cursor-pointer transition-colors duration-150 hover:bg-indigo-50/55 dark:hover:bg-indigo-950/25"
                    >
                      <TableCell className="font-medium">
                        {p.brand} {p.model}
                      </TableCell>
                      <TableCell className="text-xs text-muted-foreground tabular-nums">
                        {formatDate(p.purchasedAt)}
                      </TableCell>
                      <TableCell className="text-right text-xs font-medium tabular-nums">
                        {formatCurrency(p.purchasePrice)}
                      </TableCell>
                      <TableCell className="text-right">
                        {p.status === "IN_STOCK" ? (
                          <Badge
                            variant="secondary"
                            className="border-indigo-500/30 bg-indigo-500/10 text-indigo-700 dark:text-indigo-300"
                          >
                            Stokta
                          </Badge>
                        ) : (
                          <Badge
                            variant="secondary"
                            className="border-emerald-500/30 bg-emerald-500/10 text-emerald-700 dark:text-emerald-400"
                          >
                            Satıldı
                          </Badge>
                        )}
                      </TableCell>
                    </TableRow>
                  ))
                )}
              </TableBody>
            </Table>
          </div>
        </CardContent>
      </Card>

      <Card>
        <CardHeader>
          <CardTitle className="text-sm font-semibold">Aylık Geçmiş</CardTitle>
        </CardHeader>
        <CardContent>
          <div className="max-h-96 overflow-y-auto rounded-xl border">
            <Table>
              <TableHeader className="bg-secondary/45">
                <TableRow className="hover:bg-transparent">
                  <TableHead>Ay</TableHead>
                  <TableHead className="text-right">Alınan</TableHead>
                  <TableHead className="text-right">Alış</TableHead>
                  <TableHead className="text-right">Satılan</TableHead>
                  <TableHead className="text-right">Ciro</TableHead>
                  <TableHead className="text-right">Kâr</TableHead>
                </TableRow>
              </TableHeader>
              <TableBody>
                {history.length === 0 ? (
                  <TableRow className="hover:bg-transparent">
                    <TableCell
                      colSpan={6}
                      className="h-20 text-center text-xs text-muted-foreground"
                    >
                      Kayıt yok
                    </TableCell>
                  </TableRow>
                ) : (
                  history.map((row) => {
                    const isSelected = row.month === selectedMonth;
                    return (
                      <TableRow
                        key={row.month}
                        onClick={() => void setSelectedMonth(row.month)}
                        className={`cursor-pointer transition-colors duration-150 hover:bg-indigo-50/55 dark:hover:bg-indigo-950/25 ${
                          isSelected
                            ? "bg-indigo-50/75 font-medium dark:bg-indigo-950/35"
                            : ""
                        }`}
                      >
                        <TableCell>{formatMonthLabel(row.month)}</TableCell>
                        <TableCell className="text-right tabular-nums">
                          {formatNumber(row.purchasedCount)}
                        </TableCell>
                        <TableCell className="text-right text-xs tabular-nums">
                          {formatCurrency(row.purchasedTotal)}
                        </TableCell>
                        <TableCell className="text-right tabular-nums">
                          {formatNumber(row.soldCount)}
                        </TableCell>
                        <TableCell className="text-right text-xs tabular-nums">
                          {formatCurrency(row.soldRevenue)}
                        </TableCell>
                        <TableCell
                          className={`text-right text-xs font-semibold tabular-nums ${
                            row.profit < 0
                              ? "text-destructive"
                              : row.profit > 0
                                ? "text-emerald-700 dark:text-emerald-400"
                                : "text-muted-foreground"
                          }`}
                        >
                          {row.profit > 0 ? "+" : ""}
                          {formatCurrency(row.profit)}
                        </TableCell>
                      </TableRow>
                    );
                  })
                )}
              </TableBody>
            </Table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
