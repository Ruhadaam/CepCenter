import { useMemo } from "react";
import {
  createColumnHelper,
  createPaginatedRowModel,
  createSortedRowModel,
  flexRender,
  rowPaginationFeature,
  rowSortingFeature,
  sortFns,
  tableFeatures,
  useTable,
} from "@tanstack/react-table";
import {
  ArrowUpDown,
  ChevronLeft,
  ChevronRight,
  Search,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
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
} from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";
import type { Phone } from "@/types/phone";

const features = tableFeatures({
  rowSortingFeature,
  rowPaginationFeature,
  sortedRowModel: createSortedRowModel(),
  paginatedRowModel: createPaginatedRowModel(),
  sortFns,
});

const columnHelper = createColumnHelper<typeof features, Phone>();

export function SoldPhonesTable() {
  const phones = usePhoneStore((s) => s.phones);
  const selectedMonth = usePhoneStore((s) => s.selectedMonth);
  const soldSearch = usePhoneStore((s) => s.soldSearch);
  const soldScope = usePhoneStore((s) => s.soldScope);
  const setSoldSearch = usePhoneStore((s) => s.setSoldSearch);
  const setSoldScope = usePhoneStore((s) => s.setSoldScope);
  const openDetailDialog = usePhoneStore((s) => s.openDetailDialog);

  const monthLabel = formatMonthLabel(selectedMonth);

  const soldPhones = useMemo(() => {
    const q = soldSearch.trim().toLocaleLowerCase("tr-TR");
    return phones.filter((p) => {
      if (p.status !== "SOLD") return false;
      if (soldScope === "month") {
        const soldMonth = (p.soldAt ?? "").slice(0, 7);
        if (soldMonth !== selectedMonth) return false;
      }
      if (q) {
        const haystack =
          `${p.imei} ${p.brand} ${p.model} ${p.color} ${p.storageGb} ${p.soldTo} ${p.soldToFirstName} ${p.soldToLastName} ${p.soldToTc} ${p.saleNote}`.toLocaleLowerCase(
            "tr-TR",
          );
        if (!haystack.includes(q)) return false;
      }
      return true;
    });
  }, [phones, soldScope, selectedMonth, soldSearch]);

  const totals = useMemo(() => {
    return soldPhones.reduce(
      (acc, p) => {
        const sale = p.salePrice ?? 0;
        acc.revenue += sale;
        acc.profit += sale - p.purchasePrice;
        return acc;
      },
      { revenue: 0, profit: 0 },
    );
  }, [soldPhones]);

  const columns = useMemo(
    () =>
      columnHelper.columns([
        columnHelper.accessor("model", {
          header: "Cihaz",
          cell: (info) => {
            const row = info.row.original;
            return (
              <div className="flex items-center gap-2">
                <span className="font-semibold text-foreground">
                  {row.brand} {row.model}
                </span>
                <span className="text-xs text-muted-foreground">
                  {row.storageGb}
                </span>
              </div>
            );
          },
        }),
        columnHelper.accessor((row) => row.soldAt ?? "", {
          id: "soldAt",
          header: "Tarih",
          cell: (info) => (
            <span className="text-xs text-muted-foreground tabular-nums">
              {formatDate(info.getValue())}
            </span>
          ),
        }),
        columnHelper.accessor("purchasePrice", {
          header: "Alış",
          cell: (info) => (
            <span className="text-sm text-muted-foreground tabular-nums">
              {formatCurrency(info.getValue())}
            </span>
          ),
        }),
        columnHelper.accessor((row) => row.salePrice ?? 0, {
          id: "salePrice",
          header: "Satış",
          cell: (info) => (
            <span className="text-sm font-semibold text-foreground tabular-nums">
              {formatCurrency(info.getValue())}
            </span>
          ),
        }),
        columnHelper.accessor(
          (row) => (row.salePrice ?? 0) - row.purchasePrice,
          {
            id: "profit",
            header: "Kâr",
            cell: (info) => {
              const profit = info.getValue();
              const isLoss = profit < 0;
              return (
                <div className="text-right">
                  <Badge
                    variant={isLoss ? "destructive" : "secondary"}
                    className={
                      isLoss
                        ? "tabular-nums"
                        : "border-emerald-500/30 bg-emerald-500/10 text-emerald-700 tabular-nums dark:text-emerald-400"
                    }
                  >
                    {profit > 0 ? "+" : ""}
                    {formatCurrency(profit)}
                  </Badge>
                </div>
              );
            },
          },
        ),
      ]),
    [],
  );

  const table = useTable(
    {
      features,
      data: soldPhones,
      columns,
      initialState: {
        pagination: { pageIndex: 0, pageSize: 10 },
      },
    },
    (state) => ({
      sorting: state.sorting,
      pagination: state.pagination,
    }),
  );

  const rows = table.getRowModel().rows;
  const pageCount = table.getPageCount();
  const pageIndex = table.state.pagination.pageIndex;

  return (
    <div className="space-y-4">
      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="relative min-w-[200px] flex-1 sm:max-w-xs">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            value={soldSearch}
            onChange={(e) => setSoldSearch(e.target.value)}
            placeholder="Ara..."
            className="bg-card pl-8"
          />
        </div>

        <div className="flex items-center gap-1 rounded-xl border border-border/70 bg-secondary/70 p-1">
          <Button
            type="button"
            size="xs"
            variant={soldScope === "month" ? "default" : "ghost"}
            onClick={() => setSoldScope("month")}
          >
            {monthLabel}
          </Button>
          <Button
            type="button"
            size="xs"
            variant={soldScope === "all" ? "default" : "ghost"}
            onClick={() => setSoldScope("all")}
          >
            Tümü
          </Button>
        </div>
      </div>

      <div className="overflow-hidden rounded-xl border bg-card shadow-[0_1px_2px_oklch(0.25_0.04_260/0.04)]">
        <Table>
          <TableHeader className="bg-secondary/45">
            {table.getHeaderGroups().map((headerGroup) => (
              <TableRow key={headerGroup.id} className="hover:bg-transparent">
                {headerGroup.headers.map((header) => {
                  const canSort = header.column.getCanSort();
                  const isRight = header.column.id === "profit";
                  return (
                    <TableHead
                      key={header.id}
                      className={isRight ? "text-right" : undefined}
                    >
                      {header.isPlaceholder ? null : canSort ? (
                        <button
                          type="button"
                          onClick={header.column.getToggleSortingHandler()}
                          className={`inline-flex items-center gap-1 font-medium text-foreground/80 transition-colors duration-150 hover:text-primary ${
                            isRight ? "ml-auto" : ""
                          }`}
                        >
                          {flexRender(
                            header.column.columnDef.header,
                            header.getContext(),
                          )}
                          <ArrowUpDown className="size-3.5 text-muted-foreground" />
                        </button>
                      ) : (
                        flexRender(
                          header.column.columnDef.header,
                          header.getContext(),
                        )
                      )}
                    </TableHead>
                  );
                })}
              </TableRow>
            ))}
          </TableHeader>
          <TableBody>
            {rows.length === 0 ? (
              <TableRow className="hover:bg-transparent">
                <TableCell
                  colSpan={columns.length}
                  className="h-32 text-center"
                >
                  <p className="text-sm text-muted-foreground">
                    Satış kaydı yok
                  </p>
                </TableCell>
              </TableRow>
            ) : (
              rows.map((row) => (
                <TableRow
                  key={row.id}
                  onClick={() => openDetailDialog(row.original)}
                  className="cursor-pointer transition-colors duration-150 hover:bg-indigo-50/55 dark:hover:bg-indigo-950/25"
                >
                  {row.getAllCells().map((cell) => (
                    <TableCell key={cell.id}>
                      {flexRender(
                        cell.column.columnDef.cell,
                        cell.getContext(),
                      )}
                    </TableCell>
                  ))}
                </TableRow>
              ))
            )}
          </TableBody>
        </Table>
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
        <div className="tabular-nums">
          <strong className="text-foreground">{soldPhones.length}</strong>{" "}
          satış ·{" "}
          <strong className="text-foreground">
            {formatCurrency(totals.revenue)}
          </strong>{" "}
          · Kâr{" "}
          <strong
            className={
              totals.profit < 0
                ? "text-destructive"
                : "text-emerald-700 dark:text-emerald-400"
            }
          >
            {totals.profit > 0 ? "+" : ""}
            {formatCurrency(totals.profit)}
          </strong>
        </div>
        <div className="flex items-center gap-2">
          <span className="tabular-nums">
            {pageCount === 0 ? 0 : pageIndex + 1} / {pageCount}
          </span>
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            onClick={() => table.previousPage()}
            disabled={!table.getCanPreviousPage()}
            title="Önceki"
          >
            <ChevronLeft className="size-4" />
          </Button>
          <Button
            type="button"
            variant="outline"
            size="icon-sm"
            onClick={() => table.nextPage()}
            disabled={!table.getCanNextPage()}
            title="Sonraki"
          >
            <ChevronRight className="size-4" />
          </Button>
        </div>
      </div>
    </div>
  );
}
