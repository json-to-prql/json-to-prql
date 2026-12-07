const DATE = /^(\d{4})-(\d{2})-(\d{2})$/;
const TIME = /^(\d{2}):(\d{2})(?::(\d{2})(?:\.\d{1,6})?)?$/;
const OFFSET = /(Z|[+-]\d{2}:\d{2})$/;

function daysIn(year: number, month: number): number {
  if (month === 2) return (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0 ? 29 : 28;
  return [4, 6, 9, 11].includes(month) ? 30 : 31;
}

function isDate(value: string): boolean {
  const match = DATE.exec(value);
  if (!match) return false;
  const [year, month, day] = [Number(match[1]), Number(match[2]), Number(match[3])];
  return month >= 1 && month <= 12 && day >= 1 && day <= daysIn(year, month);
}

function isTime(value: string): boolean {
  const match = TIME.exec(value);
  if (!match) return false;
  return Number(match[1]) < 24 && Number(match[2]) < 60 && Number(match[3] ?? 0) < 60;
}

function isOffset(value: string): boolean {
  if (value === "Z") return true;
  return Number(value.slice(1, 3)) < 24 && Number(value.slice(4, 6)) < 60;
}

function isTimestamp(value: string): boolean {
  const separator = value.indexOf("T");
  if (separator < 0) return false;
  let time = value.slice(separator + 1);
  const offset = OFFSET.exec(time);
  if (offset) {
    if (!isOffset(offset[0])) return false;
    time = time.slice(0, -offset[0].length);
  }
  // A timestamp always has seconds; a bare time may omit them.
  return isDate(value.slice(0, separator)) && time.length >= 8 && isTime(time);
}

export const temporal = {
  is: { date: isDate, time: isTime, timestamp: isTimestamp },
};
