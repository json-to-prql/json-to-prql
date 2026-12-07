import { describe, expect, it } from "vitest";
import { temporal } from "./temporal.js";

describe("temporal.is", () => {
  it.each(["2024-01-01", "2024-02-29", "2000-02-29", "1999-12-31"])("date %s", (value) => {
    expect(temporal.is.date(value)).toBe(true);
  });

  it.each([
    "2023-02-29",
    "1900-02-29",
    "2024-13-01",
    "2024-04-31",
    "2024-1-1",
    "24-01-01",
    "2024-01-01 ",
  ])("not a date: %s", (value) => {
    expect(temporal.is.date(value)).toBe(false);
  });

  it.each(["00:00", "23:59", "08:30:15", "08:30:15.5", "08:30:15.123456"])("time %s", (value) => {
    expect(temporal.is.time(value)).toBe(true);
  });

  it.each(["24:00", "08:60", "08:30:60", "8:30", "08:30:15.", "08:30:15.1234567", "08:30Z"])(
    "not a time: %s",
    (value) => {
      expect(temporal.is.time(value)).toBe(false);
    },
  );

  it.each([
    "2024-01-01T14:30:00",
    "2024-01-01T14:30:00Z",
    "2024-01-01T14:30:00.123Z",
    "2024-01-01T14:30:00+05:30",
    "2024-01-01T14:30:00.5-03:00",
  ])("timestamp %s", (value) => {
    expect(temporal.is.timestamp(value)).toBe(true);
  });

  it.each([
    "2024-01-01",
    "2024-01-01 14:30:00",
    "2024-01-01T14:30",
    "2024-01-01T14:30:00z",
    "2024-01-01T14:30:00+24:00",
    "2024-01-01T14:30:00+0530",
    "2024-02-30T14:30:00Z",
  ])("not a timestamp: %s", (value) => {
    expect(temporal.is.timestamp(value)).toBe(false);
  });
});
