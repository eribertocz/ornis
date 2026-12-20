import datetime
import unittest

import lights
from tests.support import row

TODAY = datetime.date(2027, 1, 1)


class LightsTest(unittest.TestCase):
    # One test per row of the table of DEP-2.1, and one per condition of a row with several.
    def test_dep_2_1_green_when_the_needed_version_is_released(self):
        self.assertEqual(lights.light(row(promised_date="2027-01-25", released=True), TODAY), lights.GREEN)
        self.assertEqual(lights.light(row(needed_by=None, promised_date="2026-12-18", released=True), TODAY), lights.GREEN)

    def test_dep_2_1_green_when_promised_at_least_2_days_before_needed_by(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-20", promised_date="2027-01-18"), TODAY), lights.GREEN)

    def test_dep_2_1_green_without_a_promised_date_while_needed_by_is_10_days_away_or_more(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-11", promised_version=None), TODAY), lights.GREEN)

    def test_dep_2_1_yellow_when_promised_less_than_2_days_before_needed_by(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-20", promised_date="2027-01-19"), TODAY), lights.YELLOW)

    def test_dep_2_1_yellow_when_promised_on_needed_by(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-20", promised_date="2027-01-20"), TODAY), lights.YELLOW)

    def test_dep_2_1_red_when_promised_after_needed_by(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-20", promised_date="2027-01-21"), TODAY), lights.RED)

    def test_dep_2_1_red_without_a_promised_date_while_needed_by_is_less_than_10_days_away(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-10", promised_version=None), TODAY), lights.RED)

    def test_dep_2_1_white_when_needed_by_is_not_known_yet(self):
        self.assertEqual(lights.light(row(needed_by=None, promised_date="2027-01-01"), TODAY), lights.WHITE)
        self.assertEqual(lights.light(row(needed_by=None, promised_version=None), TODAY), lights.WHITE)

    def test_dep_2_2_a_needed_by_already_past_is_less_than_10_days_away(self):
        self.assertEqual(lights.days_away("2026-12-25", TODAY), -7)
        self.assertEqual(lights.light(row(needed_by="2026-12-25", promised_version=None), TODAY), lights.RED)

    def test_dep_2_2_a_row_both_yellow_and_red_is_red(self):
        self.assertEqual(lights.light(row(needed_by="2027-01-02", promised_date="2027-01-05"), TODAY), lights.RED)

    def test_dep_2_2_days_away_are_whole_days_from_the_date_of_the_day(self):
        self.assertEqual(lights.days_away("2027-01-11", TODAY), 10)
        self.assertEqual(lights.light(row(needed_by="2027-01-11", promised_version=None), TODAY + datetime.timedelta(days=1)), lights.RED)


if __name__ == "__main__":
    unittest.main()
