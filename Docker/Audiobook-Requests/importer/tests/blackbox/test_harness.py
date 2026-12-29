"""The harness itself: a port taken between picking it and the importer binding it (night 2026-12-28, rebuild test_failed "errors=1") must not fail a test class."""
import socket
import unittest

from harness import Service


class PortRace(unittest.TestCase):
    def test_port_taken_before_the_importer_binds_it_is_retried_on_a_new_one(self):
        svc = Service()
        thief = socket.socket()
        thief.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
        thief.bind(("127.0.0.1", svc.port))
        thief.listen(1)
        taken = svc.port
        try:
            svc.start()
            self.assertNotEqual(svc.port, taken)
            self.assertEqual(svc.env["PORT"], str(svc.port))
            self.assertEqual(svc.request("GET", "/health", peer="other")[0], 200)
        finally:
            thief.close()
            svc.stop()


if __name__ == "__main__":
    unittest.main()
