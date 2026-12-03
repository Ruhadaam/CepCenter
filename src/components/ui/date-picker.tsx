import { useEffect, useMemo, useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { Calendar, ChevronLeft, ChevronRight } from "lucide-react";
import { Button } from "@/components/ui/button";
import { formatShortDate, getTodayIso } from "@/lib/format";
import { cn } from "@/lib/utils";

interface DatePickerProps {
  id?: string;
  value: string;
  onChange: (value: string) => void;
  placeholder?: string;
  className?: string;
}

const WEEKDAYS = ["Pt", "Sa", "Ça", "Pe", "Cu", "Ct", "Pa"];

function extractDatePart(value: string): string {
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(value.trim());
  return match ? match[1] : getTodayIso();
}

function buildCalendarDays(viewYear: number, viewMonth: number) {
  const firstDay = new Date(viewYear, viewMonth, 1);
  const startOffset = (firstDay.getDay() + 6) % 7;
  const gridStart = new Date(viewYear, viewMonth, 1 - startOffset);

  const cells: {
    iso: string;
    day: number;
    inCurrentMonth: boolean;
  }[] = [];

  for (let i = 0; i < 42; i++) {
    const d = new Date(
      gridStart.getFullYear(),
      gridStart.getMonth(),
      gridStart.getDate() + i,
    );
    const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
    cells.push({
      iso,
      day: d.getDate(),
      inCurrentMonth: d.getMonth() === viewMonth,
    });
  }
  return cells;
}

export function DatePicker({
  id,
  value,
  onChange,
  placeholder = "Tarih seçin",
  className,
}: DatePickerProps) {
  const [open, setOpen] = useState(false);

  const selectedDate = useMemo(() => extractDatePart(value), [value]);
  const [viewDate, setViewDate] = useState<{ year: number; month: number }>(() => {
    const [y, m] = selectedDate.split("-").map(Number);
    return {
      year: Number.isFinite(y) ? y : new Date().getFullYear(),
      month: Number.isFinite(m) ? m - 1 : new Date().getMonth(),
    };
  });

  useEffect(() => {
    if (!open) return;
    const [y, m] = selectedDate.split("-").map(Number);
    if (Number.isFinite(y) && Number.isFinite(m)) {
      setViewDate({ year: y, month: m - 1 });
    }
  }, [open, selectedDate]);

  const calendarCells = useMemo(
    () => buildCalendarDays(viewDate.year, viewDate.month),
    [viewDate.year, viewDate.month],
  );

  const monthTitle = useMemo(() => {
    const label = new Intl.DateTimeFormat("tr-TR", {
      month: "long",
      year: "numeric",
    }).format(new Date(viewDate.year, viewDate.month, 1));
    return label.charAt(0).toLocaleUpperCase("tr-TR") + label.slice(1);
  }, [viewDate.year, viewDate.month]);

  const todayIso = getTodayIso();

  const shiftViewMonth = (delta: number) => {
    const d = new Date(viewDate.year, viewDate.month + delta, 1);
    setViewDate({ year: d.getFullYear(), month: d.getMonth() });
  };

  const selectDay = (iso: string) => {
    onChange(iso);
    setOpen(false);
  };

  const selectToday = () => {
    const today = getTodayIso();
    onChange(today);
    setOpen(false);
  };

  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger
        id={id}
        type="button"
        className={cn(
          "flex h-9 w-full items-center justify-between gap-2 rounded-lg border border-input bg-card px-2.5 text-sm text-foreground shadow-2xs transition-[border-color,box-shadow,transform] duration-[160ms] ease-[var(--ease-out)] outline-none select-none hover:border-indigo-300 focus-visible:border-ring focus-visible:ring-3 focus-visible:ring-ring/50 active:scale-[0.99] dark:bg-input/30 dark:hover:border-indigo-700",
          className,
        )}
      >
        <span className="flex min-w-0 items-center gap-2">
          <Calendar className="size-4 shrink-0 text-indigo-500" />
          <span className="truncate font-medium">
            {value ? formatShortDate(selectedDate) : placeholder}
          </span>
        </span>
      </Popover.Trigger>

      <Popover.Portal>
        <Popover.Positioner sideOffset={6} align="start" className="z-[60]">
          <Popover.Popup
            data-slot="popover-content"
            className="w-[256px] origin-(--transform-origin) overflow-hidden rounded-xl border border-border/80 bg-popover text-popover-foreground shadow-xl ring-1 ring-slate-900/10 transition-[opacity,transform] duration-[180ms] ease-[var(--ease-out)] outline-none data-[starting-style]:opacity-0 data-[starting-style]:scale-[0.95] data-[ending-style]:opacity-0 data-[ending-style]:scale-[0.95]"
          >
            <div className="p-3">
              <div className="mb-2.5 flex items-center justify-between">
                <button
                  type="button"
                  onClick={() => shiftViewMonth(-1)}
                  className="flex size-7 items-center justify-center rounded-lg text-muted-foreground transition-colors duration-150 hover:bg-secondary hover:text-foreground active:scale-95"
                >
                  <ChevronLeft className="size-4" />
                </button>
                <span className="text-xs font-semibold text-foreground">
                  {monthTitle}
                </span>
                <button
                  type="button"
                  onClick={() => shiftViewMonth(1)}
                  className="flex size-7 items-center justify-center rounded-lg text-muted-foreground transition-colors duration-150 hover:bg-secondary hover:text-foreground active:scale-95"
                >
                  <ChevronRight className="size-4" />
                </button>
              </div>

              <div className="mb-1 grid grid-cols-7 text-center">
                {WEEKDAYS.map((day) => (
                  <span
                    key={day}
                    className="py-1 text-[11px] font-medium text-muted-foreground"
                  >
                    {day}
                  </span>
                ))}
              </div>

              <div className="grid grid-cols-7 gap-0.5">
                {calendarCells.map((cell) => {
                  const isSelected = cell.iso === selectedDate;
                  const isToday = cell.iso === todayIso;
                  return (
                    <button
                      key={cell.iso}
                      type="button"
                      onClick={() => selectDay(cell.iso)}
                      className={cn(
                        "flex size-8 items-center justify-center rounded-lg text-xs tabular-nums transition-[background-color,color,transform] duration-150 ease-[var(--ease-out)] active:scale-95",
                        isSelected
                          ? "bg-primary font-semibold text-primary-foreground shadow-xs"
                          : isToday
                            ? "bg-indigo-50 font-semibold text-indigo-700 ring-1 ring-indigo-300/80 hover:bg-indigo-100 dark:bg-indigo-950/60 dark:text-indigo-300 dark:ring-indigo-700"
                            : cell.inCurrentMonth
                              ? "text-foreground hover:bg-secondary"
                              : "text-muted-foreground/45 hover:bg-secondary/60",
                      )}
                    >
                      {cell.day}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="flex items-center justify-end border-t bg-muted/35 px-3 py-2">
              <Button
                type="button"
                variant="ghost"
                size="xs"
                onClick={selectToday}
              >
                Bugün
              </Button>
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
