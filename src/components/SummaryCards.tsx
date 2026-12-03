import {
  PackageCheck,
  ShoppingBag,
  Smartphone,
  TrendingDown,
  TrendingUp,
} from "lucide-react";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { formatCurrency, formatNumber } from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";

export function SummaryCards() {
  const summary = usePhoneStore((s) => s.summary);

  const isLoss = summary.monthlyProfit < 0;
  const profitMargin =
    summary.soldRevenue > 0
      ? (summary.monthlyProfit / summary.soldRevenue) * 100
      : 0;

  return (
    <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
      <Card className="kpi-card-enter interactive-card border-indigo-200/60 dark:border-indigo-900/50">
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <CardTitle className="text-sm font-medium text-muted-foreground">
            Alınan
          </CardTitle>
          <span className="flex size-8 items-center justify-center rounded-lg bg-indigo-100/85 text-indigo-600 dark:bg-indigo-950/60 dark:text-indigo-300">
            <ShoppingBag className="size-4" />
          </span>
        </CardHeader>
        <CardContent>
          <div className="text-2xl font-bold tracking-tight tabular-nums">
            {formatNumber(summary.purchasedCount)} adet
          </div>
          <p className="mt-1 text-xs text-muted-foreground tabular-nums">
            {formatCurrency(summary.purchasedTotal)}
          </p>
        </CardContent>
      </Card>

      <Card className="kpi-card-enter interactive-card border-sky-200/60 dark:border-sky-900/50">
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <CardTitle className="text-sm font-medium text-muted-foreground">
            Satılan
          </CardTitle>
          <span className="flex size-8 items-center justify-center rounded-lg bg-sky-100/85 text-sky-600 dark:bg-sky-950/60 dark:text-sky-300">
            <PackageCheck className="size-4" />
          </span>
        </CardHeader>
        <CardContent>
          <div className="text-2xl font-bold tracking-tight tabular-nums">
            {formatNumber(summary.soldCount)} adet
          </div>
          <p className="mt-1 text-xs text-muted-foreground tabular-nums">
            {formatCurrency(summary.soldRevenue)}
          </p>
        </CardContent>
      </Card>

      <Card className="kpi-card-enter interactive-card border-amber-200/60 dark:border-amber-900/50">
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <CardTitle className="text-sm font-medium text-muted-foreground">
            Eldeki Stok
          </CardTitle>
          <span className="flex size-8 items-center justify-center rounded-lg bg-amber-100/85 text-amber-600 dark:bg-amber-950/60 dark:text-amber-300">
            <Smartphone className="size-4" />
          </span>
        </CardHeader>
        <CardContent>
          <div className="text-2xl font-bold tracking-tight tabular-nums">
            {formatNumber(summary.remainingStockCount)} adet
          </div>
          <p className="mt-1 text-xs text-muted-foreground tabular-nums">
            {formatCurrency(summary.remainingStockCost)}
          </p>
        </CardContent>
      </Card>

      <Card
        className={`kpi-card-enter interactive-card ${
          summary.soldCount > 0
            ? isLoss
              ? "border-rose-300/70 bg-rose-50/40 dark:border-rose-900/60 dark:bg-rose-950/20"
              : "border-emerald-300/70 bg-emerald-50/40 dark:border-emerald-900/60 dark:bg-emerald-950/20"
            : "border-emerald-200/50 dark:border-emerald-900/40"
        }`}
      >
        <CardHeader className="flex flex-row items-center justify-between pb-2">
          <CardTitle className="text-sm font-medium text-muted-foreground">
            Net Kâr
          </CardTitle>
          <span
            className={`flex size-8 items-center justify-center rounded-lg ${
              isLoss
                ? "bg-rose-100/85 text-rose-600 dark:bg-rose-950/60 dark:text-rose-300"
                : "bg-emerald-100/85 text-emerald-600 dark:bg-emerald-950/60 dark:text-emerald-300"
            }`}
          >
            {isLoss ? (
              <TrendingDown className="size-4" />
            ) : (
              <TrendingUp className="size-4" />
            )}
          </span>
        </CardHeader>
        <CardContent>
          <div
            className={`text-2xl font-bold tracking-tight tabular-nums ${
              summary.soldCount === 0
                ? "text-foreground"
                : isLoss
                  ? "text-destructive"
                  : "text-emerald-700 dark:text-emerald-400"
            }`}
          >
            {summary.monthlyProfit > 0 ? "+" : ""}
            {formatCurrency(summary.monthlyProfit)}
          </div>
          <p className="mt-1 text-xs text-muted-foreground tabular-nums">
            {summary.soldCount === 0 ? "—" : `%${profitMargin.toFixed(1)}`}
          </p>
        </CardContent>
      </Card>
    </div>
  );
}
