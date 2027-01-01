#include "../ghost_common.h"

int i2c_init(int sda, int scl, int speed);
int i2c_write(int addr, int data, int len);
int i2c_read(int addr, int reg, int len);
int spi_init(int sck, int mosi, int miso, int cs, int speed);
int spi_transfer(int data);
int uart_init(int tx, int rx, int baud);
int uart_write(int data);
int uart_read(void);
